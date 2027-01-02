//! How far a company is with its set-up.

use jiff::Timestamp;
use jiff::tz::TimeZone;
use openmind_core::first_steps::{Holds, Part};
use openmind_core::id::{Id, Person};
use openmind_ports::database::{DbFault, Sql};
use openmind_ports::repos::first_steps::FirstStepRepo;

use super::SqlRepos;
use crate::columns::{at, chosen, first, marked, word};

const PARTS: [(&str, Part); 13] = [
    ("address", Part::Address),
    ("rooms", Part::Rooms),
    ("services", Part::Services),
    ("team", Part::Team),
    ("prices", Part::Prices),
    ("private_sessions", Part::PrivateSessions),
    ("timetable", Part::Timetable),
    ("rules", Part::Rules),
    ("forms", Part::Forms),
    ("cards", Part::Cards),
    ("look", Part::Look),
    ("clients", Part::Clients),
    ("opening", Part::Opening),
];

/// One row, and each part stops at the first thing it finds. A team is more than one person, and a
/// client is someone who has no role here. Of classes, a series that goes on counts, or a single one
/// to come. What belongs to a closed studio does not count.
const DONE: &str = r#"
SELECT
  (EXISTS (SELECT 1 FROM locations JOIN studios USING (studio_id)
    WHERE archived_at IS NULL AND studios.state <> 'closed')) AS address,
  (EXISTS (SELECT 1 FROM rooms JOIN locations USING (location_id) JOIN studios USING (studio_id)
    WHERE rooms.archived_at IS NULL AND locations.archived_at IS NULL
      AND studios.state <> 'closed')) AS rooms,
  (EXISTS (SELECT 1 FROM services WHERE archived_at IS NULL)) AS services,
  ((SELECT count(DISTINCT person_id) FROM role_grants WHERE revoked_at IS NULL) > 1) AS team,
  (EXISTS (SELECT 1 FROM products JOIN prices USING (product_id)
    WHERE archived_at IS NULL AND kind IN ('drop_in','pack','membership','course')
      AND (until_at IS NULL OR until_at > ?1))) AS prices,
  (EXISTS (SELECT 1 FROM appointment_options WHERE archived_at IS NULL)) AS private_sessions,
  (EXISTS (SELECT 1 FROM series JOIN studios USING (studio_id)
    WHERE studios.state <> 'closed' AND (until_on IS NULL OR until_on >= ?2))
   OR EXISTS (SELECT 1 FROM studios WHERE studios.state <> 'closed' AND EXISTS (
    SELECT 1 FROM sessions WHERE sessions.studio_id = studios.studio_id
      AND local_on >= ?2 AND sessions.state = 'open' AND appointment_option_id IS NULL))) AS timetable,
  (EXISTS (SELECT 1 FROM studios WHERE state <> 'closed' AND policy_json LIKE '%"booking":%')) AS rules,
  (EXISTS (SELECT 1 FROM forms WHERE archived_at IS NULL AND edition IS NOT NULL)) AS forms,
  (EXISTS (SELECT 1 FROM connections
    WHERE service = 'stripe' AND state = 'working')) AS cards,
  (EXISTS (SELECT 1 FROM company WHERE brand_json LIKE '%"color":"%')) AS look,
  (EXISTS (SELECT 1 FROM people WHERE person_id > '' AND state = 'active' AND NOT EXISTS (
    SELECT 1 FROM role_grants WHERE role_grants.person_id = people.person_id))) AS clients,
  (EXISTS (SELECT 1 FROM merchants)
    AND NOT EXISTS (SELECT 1 FROM merchants WHERE state = 'setup')) AS opening
"#;

impl<S: Sql> FirstStepRepo for SqlRepos<'_, S> {
    fn holds(&self) -> Result<Holds, DbFault> {
        let found = self.0.rows(
            "SELECT (EXISTS (SELECT 1 FROM studios
                WHERE state <> 'closed' AND style <> 'private')) AS classes,
              (EXISTS (SELECT 1 FROM studios
                WHERE state <> 'closed' AND style <> 'classes')) AS private",
            &[],
            |row| {
                Ok(Holds {
                    classes: row.int("classes")? == 1,
                    private: row.int("private")? == 1,
                })
            },
        )?;
        first(found).ok_or(DbFault::Corrupt { column: "classes" })
    }

    fn done(&self, now: Timestamp) -> Result<Vec<Part>, DbFault> {
        let today = TimeZone::UTC.to_datetime(now).date().to_string();
        let asked = [at(now), today.as_str().into()];
        let found = self.0.rows(DONE, &asked, |row| marked(row, &PARTS))?;
        Ok(first(found).unwrap_or_default())
    }

    fn left_out(&self) -> Result<Vec<Part>, DbFault> {
        let sql = "SELECT part FROM left_out_steps";
        self.0.rows(sql, &[], |row| chosen(row, "part"))
    }

    fn leave_out(&self, part: Part, by: &Id<Person>, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO left_out_steps (part, person_id, at) VALUES (?, ?, ?)
             ON CONFLICT (part) DO NOTHING",
            &[word(&part)?, by.as_str().into(), at(now)],
        )?;
        Ok(())
    }

    fn take_up(&self, part: Part) -> Result<(), DbFault> {
        let sql = "DELETE FROM left_out_steps WHERE part = ?";
        self.0.run(sql, &[word(&part)?])?;
        Ok(())
    }
}
