//! What someone has on their own home page.

use jiff::Timestamp;
use openmind_core::id::{Id, Person};
use openmind_core::slug::Slug;
use openmind_ports::database::{DbFault, Sql};
use openmind_ports::repos::favorites::FavoriteRepo;

use super::SqlRepos;
use crate::columns::{as_json, at, first, json};

impl<S: Sql> FavoriteRepo for SqlRepos<'_, S> {
    fn favorites(&self, person: &Id<Person>) -> Result<Option<Vec<String>>, DbFault> {
        let sql = "SELECT keys_json FROM favorites WHERE person_id = ?";
        let found = self
            .0
            .rows(sql, &[person.as_str().into()], |row| json(row, "keys_json"))?;
        Ok(first(found))
    }

    fn set_favorites(
        &self,
        person: &Id<Person>,
        keys: &[Slug],
        now: Timestamp,
    ) -> Result<(), DbFault> {
        let keys: Vec<_> = keys.iter().map(Slug::as_str).collect();
        self.0.run(
            "INSERT INTO favorites (person_id, keys_json, changed_at) VALUES (?, ?, ?)
             ON CONFLICT (person_id) DO UPDATE SET
               keys_json = excluded.keys_json, changed_at = excluded.changed_at",
            &[person.as_str().into(), as_json(&keys)?, at(now)],
        )?;
        Ok(())
    }

    fn forget_favorites(&self, person: &Id<Person>) -> Result<(), DbFault> {
        let sql = "DELETE FROM favorites WHERE person_id = ?";
        self.0.run(sql, &[person.as_str().into()])?;
        Ok(())
    }
}
