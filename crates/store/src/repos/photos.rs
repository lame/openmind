//! The photos of people.

use jiff::Timestamp;
use openmind_core::id::{Id, Person};
use openmind_ports::database::{DbFault, Sql};
use openmind_ports::repos::media::FileRow;
use openmind_ports::repos::photos::PhotoRepo;

use super::SqlRepos;
use super::media::plain_file;
use crate::columns::first;

impl<S: Sql> PhotoRepo for SqlRepos<'_, S> {
    fn photo(&self, person: &Id<Person>) -> Result<Option<FileRow>, DbFault> {
        let found = self.0.rows(
            "SELECT files.* FROM person_photos JOIN files ON files.file_id = photo_file_id
             WHERE person_photos.person_id = ?",
            &[person.as_str().into()],
            plain_file,
        )?;
        Ok(first(found))
    }

    fn add_photo(&self, person: &Id<Person>, file: &FileRow, at: Timestamp) -> Result<(), DbFault> {
        self.add_file(file, Some(person), at)?;
        self.0.run(
            "INSERT INTO person_photos (person_id, photo_file_id) VALUES (?, ?)",
            &[person.as_str().into(), file.id.as_str().into()],
        )?;
        Ok(())
    }

    fn remove_photo(&self, person: &Id<Person>) -> Result<(), DbFault> {
        let Some(file) = self.photo(person)? else {
            return Ok(());
        };
        self.0.run(
            "DELETE FROM person_photos WHERE person_id = ?",
            &[person.as_str().into()],
        )?;
        self.0.run(
            "DELETE FROM files WHERE file_id = ?",
            &[file.id.as_str().into()],
        )?;
        Ok(())
    }
}
