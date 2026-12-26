//! The variables and secrets that were set here, and the test deployments that ask for theirs.

use jiff::Timestamp;
use openmind_core::id::{Id, Person};
use openmind_core::variable::{Deployment, Place, Variable};
use openmind_ports::database::{DbFault, Sql};
use openmind_ports::repos::variables::{DeploymentRow, TestKeyRow, VariableRepo, VariableRow};

use super::SqlRepos;
use crate::columns::{at, first, maybe_at, maybe_time, time};

impl<S: Sql> VariableRepo for SqlRepos<'_, S> {
    fn all(&self) -> Result<Vec<VariableRow>, DbFault> {
        self.0.rows(
            "SELECT name, place, value_sealed, changed_at,
               trim(given_name || ' ' || family_name) AS changed_by
             FROM variables JOIN people ON person_id = changed_by
             ORDER BY name, place",
            &[],
            |row| {
                let column = "place";
                let place = row.text(column)?.parse();
                Ok(VariableRow {
                    name: row.text("name")?,
                    place: place.map_err(|_| DbFault::Corrupt { column })?,
                    sealed: row.text("value_sealed")?,
                    changed_at: time(row, "changed_at")?,
                    changed_by: row.text("changed_by")?,
                })
            },
        )
    }

    fn set(
        &self,
        variable: Variable,
        place: &Place,
        sealed: &str,
        (by, now): (&Id<Person>, Timestamp),
    ) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO variables (name, place, value_sealed, changed_by, changed_at)
             VALUES (?, ?, ?, ?, ?)
             ON CONFLICT (name, place) DO UPDATE SET value_sealed = excluded.value_sealed,
               changed_by = excluded.changed_by, changed_at = excluded.changed_at",
            &[
                variable.as_str().into(),
                place.to_string().as_str().into(),
                sealed.into(),
                by.as_str().into(),
                at(now),
            ],
        )?;
        Ok(())
    }

    fn remove(&self, variable: Variable, place: &Place) -> Result<u64, DbFault> {
        self.0.run(
            "DELETE FROM variables WHERE name = ? AND place = ?",
            &[variable.as_str().into(), place.to_string().as_str().into()],
        )
    }

    fn deployments(&self) -> Result<Vec<DeploymentRow>, DbFault> {
        self.0.rows(
            "SELECT name, seen_at FROM test_deployments ORDER BY seen_at DESC, name",
            &[],
            |row| {
                let name = row.text("name")?.parse();
                Ok(DeploymentRow {
                    name: name.map_err(|_| DbFault::Corrupt { column: "name" })?,
                    seen_at: maybe_time(row, "seen_at")?,
                })
            },
        )
    }

    fn note_deployment(
        &self,
        name: &Deployment,
        seen_at: Option<Timestamp>,
    ) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO test_deployments (name, seen_at) VALUES (?, ?)
             ON CONFLICT (name) DO UPDATE SET seen_at = coalesce(excluded.seen_at, seen_at)",
            &[name.as_str().into(), maybe_at(seen_at)],
        )?;
        Ok(())
    }

    fn forget_deployment(&self, name: &Deployment) -> Result<u64, DbFault> {
        let place = Place::Deployment(name.clone()).to_string();
        self.0.run(
            "DELETE FROM variables WHERE place = ?",
            &[place.as_str().into()],
        )?;
        self.0.run(
            "DELETE FROM test_deployments WHERE name = ?",
            &[name.as_str().into()],
        )
    }

    fn test_key(&self) -> Result<Option<TestKeyRow>, DbFault> {
        let found = self
            .0
            .rows("SELECT key_hash, made_at FROM test_key", &[], |row| {
                Ok(TestKeyRow {
                    hash: row.text("key_hash")?,
                    made_at: time(row, "made_at")?,
                })
            })?;
        Ok(first(found))
    }

    fn set_test_key(&self, key: Option<&TestKeyRow>) -> Result<(), DbFault> {
        self.0.run("DELETE FROM test_key", &[])?;
        if let Some(key) = key {
            self.0.run(
                "INSERT INTO test_key (only_one, key_hash, made_at) VALUES (1, ?, ?)",
                &[key.hash.as_str().into(), at(key.made_at)],
            )?;
        }
        Ok(())
    }
}
