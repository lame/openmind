//! Tags that staff put on people.

use jiff::Timestamp;
use openmind_core::id::{Id, Person, Tag};
use openmind_ports::database::{DbFault, Sql};
use openmind_ports::repos::tags::{TagRepo, TagRow};

use super::SqlRepos;
use crate::columns::{at, parsed};

impl<S: Sql> TagRepo for SqlRepos<'_, S> {
    fn all(&self) -> Result<Vec<TagRow>, DbFault> {
        self.0.rows(
            "SELECT tag_id, name, color FROM tags WHERE kind = 'person' AND archived_at IS NULL
             ORDER BY name COLLATE NOCASE",
            &[],
            |row| {
                Ok(TagRow {
                    id: parsed(row, "tag_id")?,
                    name: row.text("name")?,
                    color: row.text("color")?,
                })
            },
        )
    }

    fn add(&self, tag: &TagRow) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO tags (tag_id, name, color, kind) VALUES (?, ?, ?, 'person')",
            &[
                tag.id.as_str().into(),
                tag.name.as_str().into(),
                tag.color.as_str().into(),
            ],
        )?;
        Ok(())
    }

    fn change(&self, tag: &TagRow) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE tags SET name = ?, color = ? WHERE tag_id = ?",
            &[
                tag.name.as_str().into(),
                tag.color.as_str().into(),
                tag.id.as_str().into(),
            ],
        )?;
        Ok(())
    }

    fn archive(&self, tag: &Id<Tag>, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "DELETE FROM person_tags WHERE tag_id = ?",
            &[tag.as_str().into()],
        )?;
        self.0.run(
            "UPDATE tags SET archived_at = ? WHERE tag_id = ?",
            &[at(now), tag.as_str().into()],
        )?;
        Ok(())
    }

    fn of(&self, person: &Id<Person>) -> Result<Vec<Id<Tag>>, DbFault> {
        self.0.rows(
            "SELECT tag_id FROM person_tags WHERE person_id = ? ORDER BY tag_id",
            &[person.as_str().into()],
            |row| parsed(row, "tag_id"),
        )
    }

    fn give(
        &self,
        person: &Id<Person>,
        tag: &Id<Tag>,
        by: &Id<Person>,
        now: Timestamp,
    ) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO person_tags (person_id, tag_id, source, added_by, added_at)
             VALUES (?, ?, 'staff', ?, ?) ON CONFLICT DO NOTHING",
            &[
                person.as_str().into(),
                tag.as_str().into(),
                by.as_str().into(),
                at(now),
            ],
        )?;
        Ok(())
    }

    fn take(&self, person: &Id<Person>, tag: &Id<Tag>) -> Result<(), DbFault> {
        self.0.run(
            "DELETE FROM person_tags WHERE person_id = ? AND tag_id = ?",
            &[person.as_str().into(), tag.as_str().into()],
        )?;
        Ok(())
    }
}
