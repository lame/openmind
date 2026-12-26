//! Levels of clients, and who has one by hand.

use jiff::Timestamp;
use openmind_core::id::{ClientLevel, Id, Person, PersonLevel};
use openmind_core::level::HeldLevel;
use openmind_ports::database::{DbFault, Sql};
use openmind_ports::repos::levels::{GivenLevel, HandGiven, LevelRepo, LevelRow};

use super::SqlRepos;
use crate::columns::{at, first, maybe_parsed, number, parsed};

impl<S: Sql> LevelRepo for SqlRepos<'_, S> {
    fn all(&self) -> Result<Vec<LevelRow>, DbFault> {
        self.0.rows(
            "SELECT client_level_id, name FROM client_levels WHERE archived_at IS NULL
             ORDER BY rank, client_level_id",
            &[],
            |row| {
                Ok(LevelRow {
                    id: parsed(row, "client_level_id")?,
                    name: row.text("name")?,
                })
            },
        )
    }

    fn add(&self, level: &LevelRow, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO client_levels (client_level_id, name, rank, created_at)
             SELECT ?, ?, coalesce(max(rank), 0) + 1, ? FROM client_levels",
            &[
                level.id.as_str().into(),
                level.name.as_str().into(),
                at(now),
            ],
        )?;
        Ok(())
    }

    fn rename(&self, level: &LevelRow) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE client_levels SET name = ? WHERE client_level_id = ?",
            &[level.name.as_str().into(), level.id.as_str().into()],
        )?;
        Ok(())
    }

    fn put_in_order(&self, levels: &[Id<ClientLevel>]) -> Result<(), DbFault> {
        for (rank, level) in (1_i64..).zip(levels) {
            self.0.run(
                "UPDATE client_levels SET rank = ? WHERE client_level_id = ?",
                &[rank.into(), level.as_str().into()],
            )?;
        }
        Ok(())
    }

    fn archive(&self, level: &Id<ClientLevel>, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE client_levels SET archived_at = ? WHERE client_level_id = ?",
            &[at(now), level.as_str().into()],
        )?;
        self.0.run(
            "UPDATE person_levels SET ended_at = ?
             WHERE client_level_id = ? AND ended_at IS NULL",
            &[at(now), level.as_str().into()],
        )?;
        Ok(())
    }

    fn held_by(&self, person: &Id<Person>) -> Result<Vec<HandGiven>, DbFault> {
        self.0.rows(
            "SELECT person_level_id, client_level_id, name, rank, last_day
             FROM person_levels JOIN client_levels USING (client_level_id)
             WHERE person_id = ? AND ended_at IS NULL ORDER BY rank DESC",
            &[person.as_str().into()],
            |row| {
                let held = HeldLevel {
                    level: parsed(row, "client_level_id")?,
                    name: row.text("name")?,
                    rank: number(row, "rank")?,
                    last_day: maybe_parsed(row, "last_day")?,
                };
                Ok((parsed(row, "person_level_id")?, held))
            },
        )
    }

    fn give(&self, given: &GivenLevel, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE person_levels SET ended_at = ?
             WHERE person_id = ? AND client_level_id = ? AND ended_at IS NULL",
            &[
                at(now),
                given.person.as_str().into(),
                given.level.as_str().into(),
            ],
        )?;
        let last_day = given.last_day.map(|day| day.to_string());
        self.0.run(
            "INSERT INTO person_levels (person_level_id, person_id, client_level_id, last_day,
               given_by, given_at)
             VALUES (?, ?, ?, ?, ?, ?)",
            &[
                given.id.as_str().into(),
                given.person.as_str().into(),
                given.level.as_str().into(),
                last_day.as_deref().into(),
                given.given_by.as_str().into(),
                at(now),
            ],
        )?;
        Ok(())
    }

    fn end(&self, id: &Id<PersonLevel>, now: Timestamp) -> Result<Option<Id<Person>>, DbFault> {
        let found = self.0.rows(
            "UPDATE person_levels SET ended_at = ?
             WHERE person_level_id = ? AND ended_at IS NULL RETURNING person_id",
            &[at(now), id.as_str().into()],
            |row| parsed(row, "person_id"),
        )?;
        Ok(first(found))
    }
}
