//! Changes that were proposed together.

use std::collections::BTreeMap;

use openmind_core::id::{ChangeSet, Id, Person};
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::change_sets::{
    ChangeSetRepo, ChangeSetRow, Decision, Mark, NewChangeSet,
};

use super::SqlRepos;
use crate::columns::{as_json, at, chosen, first, json, maybe_parsed, number, parsed, time, word};

const SELECT_ONE: &str = "
SELECT s.*, p.given_name || ' ' || p.family_name AS person_name, c.name AS program
FROM change_sets s JOIN people p USING (person_id)
LEFT JOIN api_grants g USING (api_grant_id) LEFT JOIN api_clients c USING (api_client_id)
WHERE s.change_set_id = ?";
const SELECT_ALL: &str = "
SELECT s.*, p.given_name || ' ' || p.family_name AS person_name, c.name AS program
FROM change_sets s JOIN people p USING (person_id)
LEFT JOIN api_grants g USING (api_grant_id) LEFT JOIN api_clients c USING (api_client_id)
WHERE ?1 IS NULL OR s.person_id = ?1
ORDER BY s.created_at DESC, s.change_set_id DESC LIMIT 100";

fn read(row: &dyn Row) -> Result<ChangeSetRow, DbFault> {
    Ok(ChangeSetRow {
        set: NewChangeSet {
            id: parsed(row, "change_set_id")?,
            title: row.text("title")?,
            grant: maybe_parsed(row, "api_grant_id")?,
            person: parsed(row, "person_id")?,
            changes: json(row, "changes_json")?,
            previews: json(row, "previews_json")?,
            needs_person: row.int("needs_person")? == 1,
            proposed_at: time(row, "created_at")?,
            expires_at: time(row, "expires_at")?,
        },
        state: chosen(row, "state")?,
        person_name: row.text("person_name")?.trim().to_owned(),
        program: row.maybe_text("program")?,
    })
}

impl<S: Sql> ChangeSetRepo for SqlRepos<'_, S> {
    fn propose(&self, new: &NewChangeSet) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO change_sets (change_set_id, title, api_grant_id, person_id, changes_json,
               previews_json, needs_person, state, created_at, expires_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, 'open', ?, ?)",
            &[
                new.id.as_str().into(),
                new.title.as_str().into(),
                new.grant.as_ref().map(Id::as_str).into(),
                new.person.as_str().into(),
                as_json(&new.changes)?,
                as_json(&new.previews)?,
                i64::from(new.needs_person).into(),
                at(new.proposed_at),
                at(new.expires_at),
            ],
        )?;
        Ok(())
    }

    fn change_set(&self, id: &Id<ChangeSet>) -> Result<Option<ChangeSetRow>, DbFault> {
        let found = self.0.rows(SELECT_ONE, &[id.as_str().into()], read)?;
        Ok(first(found))
    }

    fn change_sets(&self, of: Option<&Id<Person>>) -> Result<Vec<ChangeSetRow>, DbFault> {
        self.0.rows(SELECT_ALL, &[of.map(Id::as_str).into()], read)
    }

    fn decide(&self, id: &Id<ChangeSet>, decision: &Decision<'_>) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE change_sets SET state = ?, decided_by = ?, decided_at = ?, previews_json = ?
             WHERE change_set_id = ?",
            &[
                word(&decision.state)?,
                decision.by.as_str().into(),
                at(decision.at),
                as_json(&decision.previews)?,
                id.as_str().into(),
            ],
        )?;
        Ok(())
    }

    fn mark(&self) -> Result<Mark, DbFault> {
        let found = self.0.rows(
            "SELECT (SELECT coalesce(max(seq), 0) FROM events) AS last_event,
               (SELECT count(*) FROM sessions WHERE state IN ('draft', 'open')) AS planned",
            &[],
            |row| {
                Ok(Mark {
                    last_event: row.int("last_event")?,
                    planned_sessions: number(row, "planned")?,
                })
            },
        )?;
        first(found).ok_or(DbFault::Unavailable)
    }

    fn happened_since(&self, mark: Mark) -> Result<BTreeMap<String, u32>, DbFault> {
        let counts = self.0.rows(
            "SELECT kind, count(*) AS n FROM events WHERE seq > ? GROUP BY kind",
            &[mark.last_event.into()],
            |row| Ok((row.text("kind")?, number(row, "n")?)),
        )?;
        Ok(counts.into_iter().collect())
    }

    fn name_of(&self, id: &str) -> Result<Option<String>, DbFault> {
        let Some(sql) = id.split('_').next().and_then(name_query) else {
            return Ok(None);
        };
        let found = self
            .0
            .rows(sql, &[id.into()], |row| row.maybe_text("name"))?;
        Ok(first(found).flatten())
    }
}

/// By the start of the id. A service is called by its name in the company's own language.
fn name_query(prefix: &str) -> Option<&'static str> {
    Some(match prefix {
        "stu" => "SELECT name FROM studios WHERE studio_id = ?",
        "loc" => "SELECT name FROM locations WHERE location_id = ?",
        "roo" => "SELECT name FROM rooms WHERE room_id = ?",
        "tag" => "SELECT name FROM tags WHERE tag_id = ?",
        "lev" => "SELECT name FROM client_levels WHERE client_level_id = ?",
        "per" => {
            "SELECT trim(given_name || ' ' || family_name) AS name FROM people WHERE person_id = ?"
        }
        "bkg" => {
            "SELECT trim(given_name || ' ' || family_name) || ', ' || local_on AS name
             FROM bookings JOIN people USING (person_id) JOIN sessions USING (session_id)
             WHERE booking_id = ?"
        }
        "svc" => {
            "SELECT json_extract(said.value, '$.name') AS name
             FROM services, json_each(services.copy_json) AS said
             LEFT JOIN company ON company.default_locale = said.key
             WHERE service_id = ? ORDER BY company.default_locale IS NULL LIMIT 1"
        }
        "ser" => {
            "SELECT json_extract(said.value, '$.name') AS name
             FROM series JOIN services USING (service_id), json_each(services.copy_json) AS said
             LEFT JOIN company ON company.default_locale = said.key
             WHERE series_id = ? ORDER BY company.default_locale IS NULL LIMIT 1"
        }
        "ses" => {
            "SELECT json_extract(said.value, '$.name') || ', ' || local_on AS name
             FROM sessions JOIN services USING (service_id), json_each(services.copy_json) AS said
             LEFT JOIN company ON company.default_locale = said.key
             WHERE session_id = ? ORDER BY company.default_locale IS NULL LIMIT 1"
        }
        _ => return None,
    })
}
