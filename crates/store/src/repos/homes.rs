//! Where clients have private sessions when the instructor travels.

use jiff::Timestamp;
use openmind_core::id::{ClientPlace, Id, Person};
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::homes::{HomeRepo, HomeRow};

use super::SqlRepos;
use crate::columns::{at, first, number, parsed};

fn home(row: &dyn Row) -> Result<HomeRow, DbFault> {
    Ok(HomeRow {
        id: parsed(row, "client_place_id")?,
        person: parsed(row, "person_id")?,
        label: row.text("label")?,
        address: row.text("address_sealed")?,
        travel_minutes: number(row, "travel_minutes")?,
    })
}

impl<S: Sql> HomeRepo for SqlRepos<'_, S> {
    fn home(&self, id: &Id<ClientPlace>) -> Result<Option<HomeRow>, DbFault> {
        let rows = self.0.rows(
            "SELECT * FROM client_places WHERE client_place_id = ? AND archived_at IS NULL",
            &[id.as_str().into()],
            home,
        )?;
        Ok(first(rows))
    }

    fn homes_of(&self, person: &Id<Person>) -> Result<Vec<HomeRow>, DbFault> {
        self.0.rows(
            "SELECT * FROM client_places WHERE person_id = ? AND archived_at IS NULL
             ORDER BY client_place_id",
            &[person.as_str().into()],
            home,
        )
    }

    fn add_home(&self, row: &HomeRow) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO client_places (client_place_id, person_id, label, address_sealed,
               travel_minutes) VALUES (?, ?, ?, ?, ?)",
            &[
                row.id.as_str().into(),
                row.person.as_str().into(),
                row.label.as_str().into(),
                row.address.as_str().into(),
                i64::from(row.travel_minutes).into(),
            ],
        )?;
        Ok(())
    }

    fn set_travel(&self, id: &Id<ClientPlace>, minutes: u16) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE client_places SET travel_minutes = ? WHERE client_place_id = ?",
            &[i64::from(minutes).into(), id.as_str().into()],
        )?;
        Ok(())
    }

    fn longest_way(&self, person: &Id<Person>) -> Result<u16, DbFault> {
        let rows = self.0.rows(
            "SELECT coalesce(max(travel_minutes), 0) AS n FROM client_places WHERE person_id = ?",
            &[person.as_str().into()],
            |row| number(row, "n"),
        )?;
        Ok(first(rows).unwrap_or(0))
    }

    fn is_client_of(&self, client: &Id<Person>, instructor: &Id<Person>) -> Result<bool, DbFault> {
        let found = self.0.rows(
            "SELECT 1 AS n FROM bookings AS b JOIN session_staff AS t USING (session_id)
               WHERE b.person_id = ?1 AND t.person_id = ?2 AND t.duty = 'lead'
             UNION ALL SELECT 1 FROM standing_appointments
               WHERE person_id = ?1 AND instructor_id = ?2
             UNION ALL SELECT 1 FROM appointment_requests
               WHERE person_id = ?1 AND ?2 IN (instructor_id, offered_instructor_id) LIMIT 1",
            &[client.as_str().into(), instructor.as_str().into()],
            |row| row.int("n"),
        )?;
        Ok(!found.is_empty())
    }

    fn is_offered(&self, id: &Id<ClientPlace>, now: Timestamp) -> Result<bool, DbFault> {
        let found = self.0.rows(
            "SELECT 1 AS n FROM appointment_requests WHERE client_place_id = ? AND expires_at > ?
               AND state = 'offered' LIMIT 1",
            &[id.as_str().into(), at(now)],
            |row| row.int("n"),
        )?;
        Ok(!found.is_empty())
    }

    fn is_visited(&self, id: &Id<ClientPlace>, now: Timestamp) -> Result<bool, DbFault> {
        let found = self.0.rows(
            "SELECT 1 AS n FROM sessions WHERE client_place_id = ?1 AND ends_at > ?2
               AND state = 'open'
             UNION ALL SELECT 1 FROM standing_appointments WHERE client_place_id = ?1
               AND (until_on IS NULL OR (until_on > made_until_on AND until_on >= from_on))
             UNION ALL SELECT 1 FROM appointment_requests WHERE client_place_id = ?1
               AND state IN ('new', 'offered') AND expires_at > ?2 LIMIT 1",
            &[id.as_str().into(), at(now)],
            |row| row.int("n"),
        )?;
        Ok(!found.is_empty())
    }

    fn remove_home(&self, id: &Id<ClientPlace>, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE client_places SET archived_at = ?, address_sealed = '', label = ''
             WHERE client_place_id = ?",
            &[at(now), id.as_str().into()],
        )?;
        Ok(())
    }
}
