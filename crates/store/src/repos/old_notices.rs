//! What the old system told by itself, kept for each import.

use jiff::Timestamp;
use openmind_core::id::{Id, Import};
use openmind_core::import::notice::Notice;
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::old_notices::{HeardNotice, HeardSums, OldBooking, OldNoticeRepo};

use super::SqlRepos;
use crate::columns::{
    as_json, at, chosen, first, maybe_json, maybe_number, maybe_time, number, time, word,
};

/// How many notices a booking may bring.
const MOST: u32 = 100;

const UNKNOWN_COUNT: &str = "SELECT count(*) AS n FROM old_notices INDEXED BY old_notices_unknown
    WHERE import_id = ? AND kind = 'unknown'";
const UNKNOWN_FIELDS: &str = "SELECT fields_json FROM old_notices INDEXED BY old_notices_unknown
    WHERE import_id = ? AND kind = 'unknown'
    ORDER BY heard_at DESC, message_id DESC LIMIT 1";
const BY_NUMBER: &str = "SELECT * FROM (
       SELECT kind, class_id, who, booking_id, at, late, places, taken, message_id
       FROM old_notices INDEXED BY old_notices_booking
       WHERE import_id = ?1 AND booking_id = ?2 AND kind <> 'unknown'
         AND (class_id IS NULL OR ?3 IS NULL OR class_id = ?3)
         AND (who IS NULL OR ?4 IS NULL OR who = ?4)
       ORDER BY at DESC, message_id DESC LIMIT ?5
     ) ORDER BY at, message_id";
const BY_CLASS_PERSON: &str = "SELECT * FROM (
       SELECT kind, class_id, who, booking_id, at, late, places, taken, message_id
       FROM old_notices INDEXED BY old_notices_class
       WHERE import_id = ?1 AND kind <> 'unknown' AND class_id = ?2 AND who = ?3
         AND NOT EXISTS (
           SELECT 1 FROM import_rows AS r
           WHERE r.import_id = ?1 AND r.part = 'bookings' AND r.who = ?3
             AND r.outside_id = old_notices.booking_id AND r.outside_id <> ?4)
       ORDER BY at DESC, message_id DESC LIMIT ?5
     ) ORDER BY at, message_id";
const HEARD_OF_CLASS: &str = "SELECT heard_at FROM old_notices INDEXED BY old_notices_class
    WHERE import_id = ?1 AND class_id = ?2 AND heard_at > ?3 AND kind <> 'unknown'
    ORDER BY heard_at";
const HEARD_OF_CLIENT: &str = "SELECT class_id, heard_at FROM old_notices
      INDEXED BY old_notices_heard
    WHERE import_id = ?1 AND heard_at > ?2 AND who = ?3 AND kind <> 'unknown'
    ORDER BY heard_at";

fn notice(row: &dyn Row) -> Result<Notice, DbFault> {
    Ok(Notice {
        kind: chosen(row, "kind")?,
        class: row.maybe_text("class_id")?,
        person: row.maybe_text("who")?,
        booking: row.maybe_text("booking_id")?,
        at: time(row, "at")?,
        late: row.maybe_int("late")?.map(|late| late == 1),
        places: maybe_number(row, "places")?,
        taken: maybe_number(row, "taken")?,
    })
}

impl<S: Sql> OldNoticeRepo for SqlRepos<'_, S> {
    fn keep(
        &self,
        import: &Id<Import>,
        (message, notice): (&str, &Notice),
        now: Timestamp,
    ) -> Result<bool, DbFault> {
        let rows = self.0.run(
            "INSERT INTO old_notices (import_id, message_id, kind, class_id, who, booking_id,
               at, late, places, taken, fields_json, heard_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, NULL, ?)
             ON CONFLICT DO NOTHING",
            &[
                import.as_str().into(),
                message.into(),
                word(&notice.kind)?,
                notice.class.as_deref().into(),
                notice.person.as_deref().into(),
                notice.booking.as_deref().into(),
                at(notice.at),
                notice.late.map(i64::from).into(),
                notice.places.map(i64::from).into(),
                notice.taken.map(i64::from).into(),
                at(now),
            ],
        )?;
        Ok(rows > 0)
    }

    fn keep_unknown(
        &self,
        import: &Id<Import>,
        (message, fields): (&str, &[String]),
        now: Timestamp,
    ) -> Result<bool, DbFault> {
        let rows = self.0.run(
            "INSERT INTO old_notices (import_id, message_id, kind, fields_json, heard_at)
             VALUES (?, ?, 'unknown', ?, ?)
             ON CONFLICT DO NOTHING",
            &[
                import.as_str().into(),
                message.into(),
                as_json(fields)?,
                at(now),
            ],
        )?;
        Ok(rows > 0)
    }

    fn of(&self, import: &Id<Import>, booking: &OldBooking<'_>) -> Result<Vec<Notice>, DbFault> {
        // It is not known yet whether the notices use the same booking number as the readings, so
        // a booking matches by its number or, when its class and person are known, by both.
        let found = self.by_number(import, booking)?;
        if !found.is_empty() {
            return Ok(found);
        }
        match (booking.class, booking.person) {
            (Some(class), Some(person)) => self.by_class_person(import, booking, (class, person)),
            _ => Ok(Vec::new()),
        }
    }

    fn sums(&self, import: &Id<Import>) -> Result<HeardSums, DbFault> {
        let last_at = self.0.rows(
            "SELECT max(heard_at) AS last_at FROM old_notices WHERE import_id = ?",
            &[import.as_str().into()],
            |row| maybe_time(row, "last_at"),
        )?;
        let unknown = self
            .0
            .rows(UNKNOWN_COUNT, &[import.as_str().into()], |row| {
                number(row, "n")
            })?;
        let unheard = self.0.rows(
            "SELECT count(*) AS n, max(found_at) AS last_at FROM unheard_bookings
             WHERE import_id = ?",
            &[import.as_str().into()],
            |row| Ok((number::<u32>(row, "n")?, maybe_time(row, "last_at")?)),
        )?;
        let fields = self
            .0
            .rows(UNKNOWN_FIELDS, &[import.as_str().into()], |row| {
                maybe_json::<Vec<String>>(row, "fields_json")
            })?;
        let (unheard, last_unheard_at) = first(unheard).unwrap_or((0, None));
        Ok(HeardSums {
            last_at: first(last_at).flatten(),
            unknown: first(unknown).unwrap_or(0),
            unheard,
            last_unheard_at,
            unknown_fields: first(fields).flatten().unwrap_or_default(),
        })
    }

    fn classes_since(
        &self,
        import: &Id<Import>,
        since: Timestamp,
        most: u32,
    ) -> Result<Vec<(String, Timestamp)>, DbFault> {
        self.0.rows(
            "SELECT class_id, min(heard_at) AS heard_at
             FROM old_notices INDEXED BY old_notices_heard
             WHERE import_id = ?1 AND heard_at > ?2 AND kind <> 'unknown'
               AND class_id IS NOT NULL
             GROUP BY class_id ORDER BY min(heard_at), class_id LIMIT ?3",
            &[import.as_str().into(), at(since), i64::from(most).into()],
            |row| Ok((row.text("class_id")?, time(row, "heard_at")?)),
        )
    }

    fn heard_of_class(
        &self,
        import: &Id<Import>,
        class_id: &str,
        since: Timestamp,
    ) -> Result<Vec<Timestamp>, DbFault> {
        self.0.rows(
            HEARD_OF_CLASS,
            &[import.as_str().into(), class_id.into(), at(since)],
            |row| time(row, "heard_at"),
        )
    }

    fn heard_of_client(
        &self,
        import: &Id<Import>,
        client_id: &str,
        since: Timestamp,
    ) -> Result<Vec<HeardNotice>, DbFault> {
        self.0.rows(
            HEARD_OF_CLIENT,
            &[import.as_str().into(), at(since), client_id.into()],
            |row| {
                Ok(HeardNotice {
                    class: row.maybe_text("class_id")?,
                    at: time(row, "heard_at")?,
                })
            },
        )
    }

    fn miss(&self, import: &Id<Import>, outside_id: &str, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO unheard_bookings (import_id, outside_id, found_at) VALUES (?, ?, ?)
             ON CONFLICT DO NOTHING",
            &[import.as_str().into(), outside_id.into(), at(now)],
        )?;
        Ok(())
    }

    fn found(&self, import: &Id<Import>, outside_id: &str) -> Result<(), DbFault> {
        self.0.run(
            "DELETE FROM unheard_bookings WHERE import_id = ? AND outside_id = ?",
            &[import.as_str().into(), outside_id.into()],
        )?;
        Ok(())
    }

    fn forget(&self, import: &Id<Import>, most: u32) -> Result<bool, DbFault> {
        let notices = self.0.run(
            "DELETE FROM old_notices WHERE (import_id, message_id) IN (
               SELECT import_id, message_id FROM old_notices WHERE import_id = ? LIMIT ?)",
            &[import.as_str().into(), i64::from(most).into()],
        )?;
        let unheard = self.0.run(
            "DELETE FROM unheard_bookings WHERE (import_id, outside_id) IN (
               SELECT import_id, outside_id FROM unheard_bookings WHERE import_id = ? LIMIT ?)",
            &[import.as_str().into(), i64::from(most).into()],
        )?;
        Ok(notices.saturating_add(unheard) > 0)
    }
}

impl<S: Sql> SqlRepos<'_, S> {
    fn by_number(
        &self,
        import: &Id<Import>,
        booking: &OldBooking<'_>,
    ) -> Result<Vec<Notice>, DbFault> {
        self.0.rows(
            BY_NUMBER,
            &[
                import.as_str().into(),
                booking.id.into(),
                booking.class.into(),
                booking.person.into(),
                i64::from(MOST).into(),
            ],
            notice,
        )
    }

    fn by_class_person(
        &self,
        import: &Id<Import>,
        booking: &OldBooking<'_>,
        (class, person): (&str, &str),
    ) -> Result<Vec<Notice>, DbFault> {
        self.0.rows(
            BY_CLASS_PERSON,
            &[
                import.as_str().into(),
                class.into(),
                person.into(),
                booking.id.into(),
                i64::from(MOST).into(),
            ],
            notice,
        )
    }
}

#[cfg(test)]
mod tests {
    use openmind_ports::database::{Database as _, Sql as _, SqlValue};
    use openmind_testkit::sqlite::Sqlite;

    use super::{
        BY_CLASS_PERSON, BY_NUMBER, HEARD_OF_CLASS, HEARD_OF_CLIENT, UNKNOWN_COUNT, UNKNOWN_FIELDS,
    };
    use crate::migrations::{ALL, migrate};

    /// The step of each query that reads notices, and the index that it uses.
    fn plan(database: &Sqlite, sql: &'static str, values: &[SqlValue]) -> String {
        let asks = Box::leak(format!("EXPLAIN QUERY PLAN {sql}").into_boxed_str());
        let steps = database
            .look(|tx| tx.rows(asks, values, |row| row.text("detail")))
            .unwrap();
        steps.join(" | ")
    }

    #[test]
    fn the_notices_are_found_by_their_indexes() {
        let database = Sqlite::new().unwrap();
        migrate(&database, ALL, jiff::Timestamp::UNIX_EPOCH).unwrap();
        let found = "m".into();
        let values = [
            found,
            "b".into(),
            SqlValue::Null,
            SqlValue::Null,
            100_i64.into(),
        ];
        let by_number = plan(&database, BY_NUMBER, &values);
        assert!(by_number.contains("old_notices_booking"), "{by_number}");
        let class_values = [
            "m".into(),
            "c".into(),
            "p".into(),
            "b".into(),
            100_i64.into(),
        ];
        let by_class = plan(&database, BY_CLASS_PERSON, &class_values);
        assert!(by_class.contains("old_notices_class"), "{by_class}");
        let unknown = plan(&database, UNKNOWN_COUNT, &["m".into()]);
        assert!(unknown.contains("old_notices_unknown"), "{unknown}");
        let fields = plan(&database, UNKNOWN_FIELDS, &["m".into()]);
        assert!(fields.contains("old_notices_unknown"), "{fields}");
        let heard_class = plan(
            &database,
            HEARD_OF_CLASS,
            &["m".into(), "c".into(), 0_i64.into()],
        );
        assert!(heard_class.contains("old_notices_class"), "{heard_class}");
        let heard_client = plan(
            &database,
            HEARD_OF_CLIENT,
            &["m".into(), 0_i64.into(), "p".into()],
        );
        assert!(heard_client.contains("old_notices_heard"), "{heard_client}");
    }
}
