//! What the old system told by itself, kept for each import.

use jiff::Timestamp;
use openmind_core::id::{Id, Import};
use openmind_core::import::notice::Notice;
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::old_notices::{HeardSums, OldBooking, OldNoticeRepo};

use super::SqlRepos;
use crate::columns::{
    as_json, at, chosen, first, maybe_json, maybe_number, maybe_time, number, time, word,
};

/// How many notices a booking may bring.
const MOST: u32 = 100;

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
        let unknown = self.0.rows(
            "SELECT count(*) AS n FROM old_notices WHERE import_id = ? AND kind = 'unknown'",
            &[import.as_str().into()],
            |row| number(row, "n"),
        )?;
        let unheard = self.0.rows(
            "SELECT count(*) AS n, max(found_at) AS last_at FROM unheard_bookings
             WHERE import_id = ?",
            &[import.as_str().into()],
            |row| Ok((number::<u32>(row, "n")?, maybe_time(row, "last_at")?)),
        )?;
        let fields = self.0.rows(
            "SELECT fields_json FROM old_notices
             WHERE import_id = ? AND kind = 'unknown'
             ORDER BY heard_at DESC, message_id DESC LIMIT 1",
            &[import.as_str().into()],
            |row| maybe_json::<Vec<String>>(row, "fields_json"),
        )?;
        let (unheard, last_unheard_at) = first(unheard).unwrap_or((0, None));
        Ok(HeardSums {
            last_at: first(last_at).flatten(),
            unknown: first(unknown).unwrap_or(0),
            unheard,
            last_unheard_at,
            unknown_fields: first(fields).flatten().unwrap_or_default(),
        })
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
            "SELECT * FROM (
               SELECT kind, class_id, who, booking_id, at, late, places, taken, message_id
               FROM old_notices
               WHERE import_id = ?1 AND booking_id = ?2 AND kind <> 'unknown'
                 AND (class_id IS NULL OR ?3 IS NULL OR class_id = ?3)
                 AND (who IS NULL OR ?4 IS NULL OR who = ?4)
               ORDER BY at DESC, message_id DESC LIMIT ?5
             ) ORDER BY at, message_id",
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
            "SELECT * FROM (
               SELECT kind, class_id, who, booking_id, at, late, places, taken, message_id
               FROM old_notices
               WHERE import_id = ?1 AND kind <> 'unknown' AND class_id = ?2 AND who = ?3
                 AND NOT EXISTS (
                   SELECT 1 FROM import_rows AS r
                   WHERE r.import_id = ?1 AND r.part = 'bookings' AND r.who = ?3
                     AND r.outside_id = old_notices.booking_id AND r.outside_id <> ?4)
               ORDER BY at DESC, message_id DESC LIMIT ?5
             ) ORDER BY at, message_id",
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
