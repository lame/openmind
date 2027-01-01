//! Reads what a studio takes with it. Each list is read in the order of its own key, so a page of a
//! large one is as quick as of a small one.

use jiff::civil::Date;
use openmind_core::import::ImportPart;
use openmind_core::import::columns::Field;
use openmind_core::import::record::Record;
use openmind_core::product::ProductTerms;
use openmind_ports::database::{Change, DbFault, Row, Sql, Table};
use openmind_ports::repos::exports::{
    Era, ExportNote, ExportRepo, ExportedRow, RowsWanted, Shape, WholeRows,
};
use serde_json::Value;
use std::collections::BTreeMap;

use super::SqlRepos;
use super::passes::lasts;
use crate::columns::{at, json, maybe_json, maybe_parsed, maybe_time, parsed, time};

/// What a thing with texts in several languages is called in the company's own one.
macro_rules! name_of {
    ($copy:literal) => {
        concat!(
            "coalesce(json_extract(",
            $copy,
            ", '$.\"' || (SELECT default_locale FROM company) || '\".name'),
              (SELECT json_extract(value, '$.name') FROM json_each(",
            $copy,
            ") LIMIT 1))"
        )
    };
}

/// The pass that a booking used, if it is one that moves too.
macro_rules! pass_of_booking {
    () => {
        "(SELECT u.entitlement_id FROM entitlement_uses AS u JOIN entitlements USING (entitlement_id)
          WHERE u.booking_id = b.booking_id AND source <> 'membership'
          GROUP BY u.entitlement_id HAVING sum(u.uses) > 0 LIMIT 1)"
    };
}

/// Whether the pass stands still, because a bank took the money for it back.
macro_rules! is_stopped {
    () => {
        "EXISTS (SELECT 1 FROM stopped_payments JOIN order_lines USING (order_id)
          WHERE e.source = 'order' AND order_line_id = e.source_id)"
    };
}

macro_rules! lead_of_session {
    () => {
        "(SELECT trim(given_name || ' ' || family_name) FROM session_staff JOIN people USING (person_id)
          WHERE session_id = s.session_id ORDER BY duty = 'lead' DESC, person_id LIMIT 1)"
    };
}

const PEOPLE: &str = "
SELECT person_id AS key, NULL AS at, json_object(
  'person_id', person_id,
  'given_name', given_name,
  'family_name', nullif(family_name, ''),
  'email', (SELECT value FROM contact_points WHERE person_id = p.person_id AND kind = 'email'
    ORDER BY is_primary DESC, sign_in DESC, value LIMIT 1),
  'phone', (SELECT value FROM contact_points WHERE person_id = p.person_id AND kind = 'phone'
    ORDER BY is_primary DESC, value LIMIT 1),
  'born_on', born_on,
  'marketing', (SELECT CASE state WHEN 'granted' THEN 'yes' WHEN 'refused' THEN 'no' END FROM consents
    WHERE person_id = p.person_id AND channel = 'email' AND purpose = 'marketing'),
  'tags', (SELECT group_concat(name, '; ') FROM person_tags JOIN tags USING (tag_id)
    WHERE person_id = p.person_id AND archived_at IS NULL),
  'last_visit_on', (SELECT max(day) FROM (
    SELECT max(local_on) AS day FROM bookings AS b JOIN sessions USING (session_id)
    WHERE b.person_id = p.person_id AND b.state = 'attended'
    UNION ALL SELECT max(on_day) FROM past_visits
    WHERE person_id = p.person_id AND outcome IN ('attended', 'unknown')))
) AS record
FROM people AS p
WHERE person_id > ?3 AND state IN ('active', 'archived') AND ?1 <> '' AND ?2 <> ''
ORDER BY person_id LIMIT ?4";

const CREDIT: &str = "
SELECT person_id AS key, NULL AS at,
  json_object('person_id', person_id, 'amount', CAST(sum(amount_cents) AS TEXT)) AS record
FROM credit_moves WHERE person_id > ?3 AND merchant_id = ?1 AND ?2 <> ''
GROUP BY person_id HAVING sum(amount_cents) > 0 ORDER BY person_id LIMIT ?4";

const GIFT_CARDS: &str = "
SELECT gift_card_id AS key, NULL AS at, json_object('gift_code', code_sealed,
  'amount', CAST(amount_cents AS TEXT), 'expires_on', last_day) AS record
FROM gift_cards WHERE gift_card_id > ?3 AND +merchant_id = ?1 AND state = 'active'
  AND (last_day IS NULL OR last_day >= ?2)
ORDER BY gift_card_id LIMIT ?4";

/// One that began with its first use gets its days from [`say_first_use`].
/// One that is used up comes along while a booking to come still holds a visit of it. One that
/// stands still because a bank took the money for it back is like one that is used up.
const PASSES: &str = concat!(
    "SELECT entitlement_id AS key, e.created_at AS at, json_object(
  'person_id', person_id,
  'pass_id', entitlement_id,
  'product', ",
    name_of!("p.copy_json"),
    ",
  'visits_left', CASE WHEN ",
    is_stopped!(),
    " THEN '0' WHEN uses_granted IS NULL THEN 'unlimited' ELSE CAST(uses_granted
    - (SELECT coalesce(sum(uses), 0) FROM entitlement_uses WHERE entitlement_id = e.entitlement_id)
    AS TEXT) END,
  'visits_total', CASE WHEN uses_granted IS NOT NULL THEN CAST(uses_granted AS TEXT)
    WHEN NOT ",
    is_stopped!(),
    " THEN 'unlimited' END,
  'starts_on', starts_on,
  'expires_on', expires_on,
  'value_left', CAST(iif(",
    is_stopped!(),
    ", 0, value_cents - (SELECT coalesce(sum(value_cents), 0) FROM entitlement_uses
    WHERE entitlement_id = e.entitlement_id)) AS TEXT)
) AS record,
  iif(starts_on IS NULL, p.terms_json, NULL) AS terms_json,
  (SELECT min(local_on) FROM bookings JOIN sessions USING (session_id)
    WHERE starts_on IS NULL AND booking_id IN (SELECT booking_id FROM entitlement_uses
      WHERE entitlement_id = e.entitlement_id GROUP BY booking_id HAVING sum(uses) > 0)) AS first_used
FROM entitlements AS e CROSS JOIN products AS p USING (product_id)
WHERE entitlement_id > ?3 AND +e.merchant_id = ?1 AND source <> 'membership'
  AND state IN ('active', 'paused') AND (expires_on IS NULL OR expires_on >= ?2)
  AND (((uses_granted IS NULL
      OR uses_granted > (SELECT coalesce(sum(uses), 0) FROM entitlement_uses
        WHERE entitlement_id = e.entitlement_id))
      AND NOT ",
    is_stopped!(),
    ")
    OR EXISTS (SELECT 1 FROM entitlement_uses AS u JOIN bookings AS b USING (booking_id)
      JOIN sessions USING (session_id)
      WHERE u.entitlement_id = e.entitlement_id AND b.state = 'booked' AND local_on >= ?2))
ORDER BY entitlement_id LIMIT ?4"
);

/// The visits are those that are left of the period of today.
const MEMBERSHIPS: &str = concat!(
    "SELECT membership_id AS key, NULL AS at, json_object(
  'person_id', person_id,
  'membership_id', membership_id,
  'product', ",
    name_of!("p.copy_json"),
    ",
  'price', CAST(json_extract(m.terms_json, '$.price') AS TEXT),
  'next_bill_on', next_bill_on,
  'billed_every', json_extract(m.terms_json, '$.terms.every.count') || ' '
    || json_extract(m.terms_json, '$.terms.every.type'),
  'membership_state', state,
  'visits_left', coalesce((SELECT CASE WHEN uses_granted IS NULL THEN 'unlimited' ELSE CAST(uses_granted
      - (SELECT coalesce(sum(uses), 0) FROM entitlement_uses WHERE entitlement_id = e.entitlement_id)
      AS TEXT) END
    FROM entitlements AS e WHERE e.person_id = m.person_id AND source = 'membership'
      AND source_id GLOB m.membership_id || '/*' AND starts_on <= ?2 AND expires_on >= ?2
    ORDER BY starts_on DESC LIMIT 1),
    iif(json_extract(m.terms_json, '$.terms.uses.type') = 'unlimited', 'unlimited', NULL)),
  'visits_total', coalesce(CAST(json_extract(m.terms_json, '$.terms.uses.count') AS TEXT), 'unlimited'),
  'committed_until', committed_until_on,
  'ends_on', end_on,
  'frozen_until', (SELECT max(until_on) FROM membership_freezes
    WHERE membership_id = m.membership_id AND state = 'running')
) AS record
FROM memberships AS m CROSS JOIN products AS p USING (product_id)
WHERE membership_id > ?3 AND +m.merchant_id = ?1 AND state IN ('active', 'frozen', 'past_due', 'ending')
ORDER BY membership_id LIMIT ?4"
);

const SESSIONS: &str = concat!(
    "SELECT session_id AS key, NULL AS at, json_object(
  'session_id', session_id,
  'service', ",
    name_of!("v.copy_json"),
    ",
  'day', local_on,
  'time', substr(local_time, 1, 5),
  'minutes', CAST((ends_at - starts_at) / 60000 AS TEXT),
  'staff', ",
    lead_of_session!(),
    ",
  'room', (SELECT name FROM rooms WHERE room_id = s.room_id),
  'capacity', CAST(capacity + online_capacity AS TEXT)
) AS record
FROM sessions AS s CROSS JOIN services AS v USING (service_id)
WHERE session_id > ?3 AND +state = 'open' AND appointment_option_id IS NULL AND local_on >= ?2
  AND studio_id IN (SELECT studio_id FROM studios WHERE merchant_id = ?1)
ORDER BY session_id LIMIT ?4"
);

/// Of all bookings there ever were only a few are to come, so it begins with the days.
const BOOKINGS: &str = concat!(
    "SELECT booking_id AS key, NULL AS at, json_object(
  'person_id', person_id,
  'booking_id', booking_id,
  'session_id', session_id,
  'service', ",
    name_of!("v.copy_json"),
    ",
  'day', local_on,
  'time', substr(local_time, 1, 5),
  'pass_id', ",
    pass_of_booking!(),
    ",
  'booking_state', iif(b.state = 'booked', 'booked', 'waiting'),
  'waitlist_place', iif(b.state = 'booked', NULL, CAST((SELECT count(*) FROM bookings AS o
    WHERE o.session_id = b.session_id AND o.state IN ('waitlisted', 'offered')
      AND coalesce(o.waitlist_order, 0) <= coalesce(b.waitlist_order, 0)) AS TEXT))
) AS record
FROM sessions AS s CROSS JOIN bookings AS b USING (session_id) CROSS JOIN services AS v USING (service_id)
WHERE booking_id > ?3 AND b.state IN ('booked', 'waitlisted', 'offered') AND +s.state = 'open'
  AND appointment_option_id IS NULL AND local_on >= ?2
  AND studio_id IN (SELECT studio_id FROM studios WHERE merchant_id = ?1)
ORDER BY booking_id LIMIT ?4"
);

const APPOINTMENTS: &str = concat!(
    "SELECT booking_id AS key, NULL AS at, json_object(
  'person_id', person_id,
  'booking_id', booking_id,
  'service', ",
    name_of!("a.copy_json"),
    ",
  'staff', ",
    lead_of_session!(),
    ",
  'day', local_on,
  'time', substr(local_time, 1, 5),
  'minutes', CAST((ends_at - starts_at) / 60000 AS TEXT),
  'pass_id', ",
    pass_of_booking!(),
    ",
  'booking_state', 'booked'
) AS record
FROM sessions AS s CROSS JOIN bookings AS b USING (session_id)
  CROSS JOIN appointment_options AS a USING (appointment_option_id)
WHERE booking_id > ?3 AND b.state = 'booked' AND +s.state = 'open' AND local_on >= ?2
  AND studio_id IN (SELECT studio_id FROM studios WHERE merchant_id = ?1)
ORDER BY booking_id LIMIT ?4"
);

/// Someone booked a class that is over, and nobody noted whether they came: that is said by nothing.
const VISITS_HERE: &str = concat!(
    "SELECT booking_id AS key, NULL AS at, json_object(
  'person_id', person_id,
  'booking_id', booking_id,
  'service', coalesce((SELECT ",
    name_of!("a.copy_json"),
    " FROM appointment_options AS a WHERE a.appointment_option_id = s.appointment_option_id), ",
    name_of!("v.copy_json"),
    "),
  'day', local_on,
  'staff', ",
    lead_of_session!(),
    ",
  'booking_state', nullif(b.state, 'booked')
) AS record
FROM bookings AS b CROSS JOIN sessions AS s USING (session_id) CROSS JOIN services AS v USING (service_id)
WHERE booking_id > ?3 AND local_on <= ?2
  AND (b.state IN ('attended', 'no_show', 'late_cancelled') OR (b.state = 'booked' AND s.state = 'finished'))
  AND +studio_id IN (SELECT studio_id FROM studios WHERE merchant_id = ?1)
ORDER BY booking_id LIMIT ?4"
);

const VISITS_BEFORE: &str = "
SELECT json_array(import_id, outside_id) AS key, NULL AS at, json_object(
  'person_id', person_id,
  'booking_id', import_id || '/' || outside_id,
  'service', service_name,
  'day', on_day,
  'staff', instructor_name,
  'booking_state', nullif(outcome, 'unknown')
) AS record
FROM past_visits
WHERE (import_id, outside_id) > (coalesce(?3 ->> 0, ''), coalesce(?3 ->> 1, '')) AND ?2 <> ''
  AND import_id IN (SELECT import_id FROM imports WHERE merchant_id = ?1)
ORDER BY import_id, outside_id LIMIT ?4";

/// A sale without a buyer is about nobody, so it is only in the tables.
const SALES_HERE: &str = concat!(
    "SELECT order_line_id AS key, paid_at AS at, json_object(
  'person_id', coalesce(for_person_id, buyer_id),
  'sale_id', order_line_id,
  'description', ",
    name_of!("p.copy_json"),
    ",
  'total', CAST(l.total_cents AS TEXT),
  'paid_with', (SELECT group_concat(DISTINCT tender) FROM payments
    WHERE order_id = o.order_id AND state = 'succeeded')
) AS record
FROM order_lines AS l CROSS JOIN orders AS o USING (order_id) CROSS JOIN products AS p USING (product_id)
WHERE order_line_id > ?3 AND o.merchant_id = ?1 AND paid_at IS NOT NULL AND ?2 <> ''
  AND o.state IN ('paid', 'part_refunded', 'refunded') AND coalesce(for_person_id, buyer_id) IS NOT NULL
ORDER BY order_line_id LIMIT ?4"
);

const SALES_BEFORE: &str = "
SELECT json_array(import_id, outside_id) AS key, NULL AS at, json_object(
  'person_id', person_id,
  'sale_id', import_id || '/' || outside_id,
  'description', description,
  'day', on_day,
  'total', CAST(total_cents AS TEXT),
  'paid_with', paid_with
) AS record
FROM past_sales
WHERE (import_id, outside_id) > (coalesce(?3 ->> 0, ''), coalesce(?3 ->> 1, '')) AND ?2 <> ''
  AND import_id IN (SELECT import_id FROM imports WHERE merchant_id = ?1)
ORDER BY import_id, outside_id LIMIT ?4";

// `CROSS JOIN` and `+` above keep the order of the key. Otherwise all is read and sorted for every page.
// What is to come is the other way round.

/// `None`: nothing of that kind is kept there. Saved cards belong to Stripe, which gives them out
/// itself.
fn sql(part: ImportPart, era: Era) -> Option<&'static str> {
    match (part, era) {
        (ImportPart::PastVisits, Era::Before) => Some(VISITS_BEFORE),
        (ImportPart::PastSales, Era::Before) => Some(SALES_BEFORE),
        (_, Era::Before) | (ImportPart::SavedCards, Era::Here) => None,
        (ImportPart::People, Era::Here) => Some(PEOPLE),
        (ImportPart::Credit, Era::Here) => Some(CREDIT),
        (ImportPart::GiftCards, Era::Here) => Some(GIFT_CARDS),
        (ImportPart::Passes, Era::Here) => Some(PASSES),
        (ImportPart::Memberships, Era::Here) => Some(MEMBERSHIPS),
        (ImportPart::Sessions, Era::Here) => Some(SESSIONS),
        (ImportPart::Bookings, Era::Here) => Some(BOOKINGS),
        (ImportPart::Appointments, Era::Here) => Some(APPOINTMENTS),
        (ImportPart::PastVisits, Era::Here) => Some(VISITS_HERE),
        (ImportPart::PastSales, Era::Here) => Some(SALES_HERE),
    }
}

/// A pass that began with its first use has days now, which its row does not keep.
fn say_first_use(row: &dyn Row, record: &mut Record) -> Result<(), DbFault> {
    let terms: Option<ProductTerms> = maybe_json(row, "terms_json")?;
    let first: Option<Date> = maybe_parsed(row, "first_used")?;
    if let Some((terms, first)) = terms.zip(first) {
        record.set(Field::StartsOn, first.to_string());
        if let Some(last) = lasts(&terms).last_day(first) {
            record.set(Field::ExpiresOn, last.to_string());
        }
    }
    Ok(())
}

impl<S: Sql> SqlRepos<'_, S> {
    fn table(&self, name: &str) -> Result<Option<Table>, DbFault> {
        let mut tables = self.0.tables()?.into_iter();
        Ok(tables.find(|table| table.name() == name))
    }
}

impl<S: Sql> ExportRepo for SqlRepos<'_, S> {
    fn note(&self, note: &ExportNote) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO exports (export_id, by_person_id, at) VALUES (?, ?, ?)",
            &[
                note.id.as_str().into(),
                note.by.as_str().into(),
                at(note.at),
            ],
        )?;
        Ok(())
    }

    fn notes(&self, most: u32) -> Result<Vec<ExportNote>, DbFault> {
        let sql = "SELECT * FROM exports ORDER BY at DESC, export_id DESC LIMIT ?";
        self.0.rows(sql, &[i64::from(most).into()], |row| {
            Ok(ExportNote {
                id: parsed(row, "export_id")?,
                by: parsed(row, "by_person_id")?,
                at: time(row, "at")?,
            })
        })
    }

    fn rows(&self, wanted: &RowsWanted<'_>) -> Result<Vec<ExportedRow>, DbFault> {
        let Some(sql) = sql(wanted.part, wanted.era) else {
            return Ok(Vec::new());
        };
        // An empty place is no JSON, which the lists from before read.
        let after = match (wanted.era, wanted.after) {
            (Era::Before, "") => "[]",
            (Era::Before | Era::Here, after) => after,
        };
        let values = [
            wanted.merchant.as_str().into(),
            wanted.today.to_string().as_str().into(),
            after.into(),
            i64::from(wanted.most).into(),
        ];
        self.0.rows(sql, &values, |row| {
            let said: BTreeMap<Field, Option<String>> = json(row, "record")?;
            let mut record = Record::default();
            let said = said.into_iter();
            for (field, value) in said.filter_map(|(field, value)| Some((field, value?))) {
                record.set(field, value);
            }
            if wanted.part == ImportPart::Passes {
                say_first_use(row, &mut record)?;
            }
            Ok(ExportedRow {
                key: row.text("key")?,
                record,
                at: maybe_time(row, "at")?,
            })
        })
    }

    fn shapes(&self) -> Result<Vec<Shape>, DbFault> {
        let tables = self.0.tables()?.into_iter();
        let shapes = tables.map(|table| Shape {
            name: table.name().to_owned(),
            columns: table.columns().to_vec(),
        });
        Ok(shapes.collect())
    }

    fn page(
        &self,
        table: &str,
        after: Option<&str>,
        most: u16,
    ) -> Result<Option<WholeRows>, DbFault> {
        let Some(table) = self.table(table)? else {
            return Ok(None);
        };
        // Long rows do not fit together, so they come one by one.
        let Some(page) = self.0.page_that_fits(&table, after, most)?.0 else {
            return Ok(None);
        };
        let broken = |_| DbFault::Corrupt { column: "rows" };
        let rows = page.rows.lines().map(|row| {
            let groups: Vec<Vec<Value>> = serde_json::from_str(row).map_err(broken)?;
            Ok(groups.into_iter().flatten().collect())
        });
        let mut rows = rows.collect::<Result<Vec<Vec<Value>>, _>>()?;
        if let (true, Some(row)) = (page.is_cut, rows.last_mut()) {
            put_together(row, self.0.rests(&table, &page.last)?);
        }
        Ok(Some(WholeRows {
            rows,
            last: page.last,
        }))
    }
}

/// Each text goes on with what was cut off it.
fn put_together(row: &mut [Value], rests: Vec<Change>) {
    for rest in rests {
        if let Change::Rest { part, text, .. } = rest
            && let Some(Value::String(begun)) = row.get_mut(part)
        {
            begun.push_str(&text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use openmind_ports::database::Database as _;
    use openmind_testkit::sqlite::Sqlite;

    #[test]
    fn a_long_text_comes_along_whole() {
        let database = Sqlite::new().unwrap();
        let (steps, now) = (crate::migrations::ALL, jiff::Timestamp::UNIX_EPOCH);
        crate::migrations::migrate(&database, steps, now).unwrap();
        let long = "\u{1}é".repeat(400_000);
        let pages = database.transact(|tx| {
            for name in ["a", &long, "b"] {
                tx.run(
                    "INSERT INTO tags SELECT 'tag_' || count(*), ?, '#336699', 'person', NULL, NULL
                     FROM tags",
                    &[name.into()],
                )?;
            }
            let repos = SqlRepos(tx);
            let mut names = Vec::new();
            let mut after = None;
            while let Some(WholeRows { rows, last }) = repos.page("tags", after.as_deref(), 100)? {
                names.extend(rows.into_iter().map(|row| row[1].clone()));
                after = Some(last);
            }
            Ok::<_, DbFault>(names)
        });
        let long = Value::from(long);
        assert_eq!(pages.unwrap(), [Value::from("a"), long, Value::from("b")]);
    }

    /// Otherwise the last page of a large studio takes as long as the first, and each reads it all.
    #[test]
    fn no_list_is_sorted_for_each_page() {
        let database = Sqlite::new().unwrap();
        crate::migrations::migrate(
            &database,
            crate::migrations::ALL,
            jiff::Timestamp::UNIX_EPOCH,
        )
        .unwrap();
        let lists = ImportPart::ALL.into_iter();
        let lists = lists.flat_map(|part| [Era::Here, Era::Before].map(|era| (part, era)));
        for (part, era) in lists {
            // Those begin with the days to come, which are few.
            if matches!(
                part,
                ImportPart::Sessions | ImportPart::Bookings | ImportPart::Appointments
            ) {
                continue;
            }
            let Some(sql) = sql(part, era) else { continue };
            let asks: &'static str =
                Box::leak(format!("EXPLAIN QUERY PLAN {sql}").into_boxed_str());
            let values = ["m", "2027-01-05", "[]", "1"].map(Into::into);
            let step = |row: &dyn Row| Ok((row.int("parent")?, row.text("detail")?));
            let steps: Result<Vec<(i64, String)>, DbFault> =
                database.look(|tx| tx.rows(asks, &values, step));
            // What belongs to another step sorts only what one row has, such as its addresses.
            let steps = steps
                .unwrap()
                .into_iter()
                .filter(|(parent, _)| *parent == 0);
            for (_, step) in steps {
                assert!(!step.contains("TEMP B-TREE"), "{part:?}: {step}");
            }
        }
    }
}
