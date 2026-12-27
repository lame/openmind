//! Classes that need someone else to give them.

use std::collections::BTreeMap;

use jiff::Timestamp;
use openmind_core::id::{Id, Person, Service, Session, Studio, Substitution};
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::substitutes::{SubstituteRepo, SubstitutionRow, Teachers};

use super::SqlRepos;
use crate::columns::{
    at, chosen, first, maybe_at, maybe_parsed, maybe_time, number, parsed, time, word,
};

fn substitution(row: &dyn Row) -> Result<SubstitutionRow, DbFault> {
    Ok(SubstitutionRow {
        id: parsed(row, "substitution_id")?,
        session: parsed(row, "session_id")?,
        instructor: maybe_parsed(row, "instructor_id")?,
        asked_by: parsed(row, "asked_by")?,
        taken_by: maybe_parsed(row, "taken_by")?,
        state: chosen(row, "state")?,
        note: row.text("note")?,
        starts_at: time(row, "starts_at")?,
        warn_at: time(row, "warn_at")?,
        warned_at: maybe_time(row, "warned_at")?,
        asked_at: time(row, "asked_at")?,
        settled_at: maybe_time(row, "settled_at")?,
        version: number(row, "version")?,
    })
}

impl<S: Sql> SubstituteRepo for SqlRepos<'_, S> {
    fn substitution(&self, id: &Id<Substitution>) -> Result<Option<SubstitutionRow>, DbFault> {
        let rows = self.0.rows(
            "SELECT * FROM substitution_requests WHERE substitution_id = ?",
            &[id.as_str().into()],
            substitution,
        )?;
        Ok(first(rows))
    }

    fn live_substitution(&self, session: &Id<Session>) -> Result<Option<SubstitutionRow>, DbFault> {
        let rows = self.0.rows(
            "SELECT * FROM substitution_requests
             WHERE session_id = ? AND state IN ('open', 'waiting')",
            &[session.as_str().into()],
            substitution,
        )?;
        Ok(first(rows))
    }

    fn live_substitutions(&self, studio: &Id<Studio>) -> Result<Vec<SubstitutionRow>, DbFault> {
        self.0.rows(
            "SELECT r.* FROM substitution_requests AS r JOIN sessions AS s USING (session_id)
             WHERE s.studio_id = ? AND r.state IN ('open', 'waiting')
             ORDER BY r.starts_at, r.substitution_id",
            &[studio.as_str().into()],
            substitution,
        )
    }

    fn keep_substitution(&self, row: &SubstitutionRow) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO substitution_requests (substitution_id, session_id, instructor_id,
               asked_by, taken_by, state, note, starts_at, warn_at, warned_at, asked_at,
               settled_at, version)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT (substitution_id) DO UPDATE SET taken_by = excluded.taken_by,
               state = excluded.state, note = excluded.note,
               starts_at = excluded.starts_at,
               warn_at = excluded.warn_at, warned_at = excluded.warned_at,
               settled_at = excluded.settled_at, version = excluded.version",
            &[
                row.id.as_str().into(),
                row.session.as_str().into(),
                row.instructor.as_ref().map(Id::as_str).into(),
                row.asked_by.as_str().into(),
                row.taken_by.as_ref().map(Id::as_str).into(),
                word(&row.state)?,
                row.note.as_str().into(),
                at(row.starts_at),
                at(row.warn_at),
                maybe_at(row.warned_at),
                at(row.asked_at),
                maybe_at(row.settled_at),
                i64::from(row.version).into(),
            ],
        )?;
        Ok(())
    }

    fn noes(&self, id: &Id<Substitution>) -> Result<Vec<Id<Person>>, DbFault> {
        self.0.rows(
            "SELECT person_id FROM substitution_noes WHERE substitution_id = ? ORDER BY person_id",
            &[id.as_str().into()],
            |row| parsed(row, "person_id"),
        )
    }

    fn add_no(
        &self,
        id: &Id<Substitution>,
        person: &Id<Person>,
        now: Timestamp,
    ) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO substitution_noes (substitution_id, person_id, at) VALUES (?, ?, ?)
             ON CONFLICT DO NOTHING",
            &[id.as_str().into(), person.as_str().into(), at(now)],
        )?;
        Ok(())
    }

    fn forget_noes(&self, id: &Id<Substitution>) -> Result<(), DbFault> {
        self.0.run(
            "DELETE FROM substitution_noes WHERE substitution_id = ?",
            &[id.as_str().into()],
        )?;
        Ok(())
    }

    fn due_substitutions(
        &self,
        now: Timestamp,
        most: u32,
    ) -> Result<Vec<SubstitutionRow>, DbFault> {
        self.0.rows(
            "SELECT * FROM substitution_requests
             WHERE state IN ('open', 'waiting')
               AND (starts_at <= ?1 OR (state = 'open' AND warned_at IS NULL AND warn_at <= ?1))
             ORDER BY starts_at, substitution_id LIMIT ?2",
            &[at(now), i64::from(most).into()],
            substitution,
        )
    }

    fn next_substitution(&self) -> Result<Option<Timestamp>, DbFault> {
        let rows = self.0.rows(
            "SELECT min(iif(state = 'open' AND warned_at IS NULL, warn_at, starts_at)) AS next
             FROM substitution_requests WHERE state IN ('open', 'waiting')",
            &[],
            |row| maybe_time(row, "next"),
        )?;
        Ok(first(rows).flatten())
    }

    fn teachers(&self) -> Result<Teachers, DbFault> {
        let rows = self.0.rows(
            "SELECT service_id, person_id FROM service_teachers ORDER BY service_id, person_id",
            &[],
            |row| Ok((parsed(row, "service_id")?, parsed(row, "person_id")?)),
        )?;
        let mut teachers: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for (service, person) in rows {
            teachers.entry(service).or_default().push(person);
        }
        Ok(teachers)
    }

    fn set_teachers(&self, service: &Id<Service>, people: &[Id<Person>]) -> Result<(), DbFault> {
        self.0.run(
            "DELETE FROM service_teachers WHERE service_id = ?",
            &[service.as_str().into()],
        )?;
        for person in people {
            self.0.run(
                "INSERT INTO service_teachers (service_id, person_id) VALUES (?, ?)
                 ON CONFLICT DO NOTHING",
                &[service.as_str().into(), person.as_str().into()],
            )?;
        }
        Ok(())
    }
}
