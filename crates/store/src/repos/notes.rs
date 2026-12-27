//! Notes that staff keep about a client.

use openmind_core::id::{Id, Note, Person, Session};
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::Saved;
use openmind_ports::repos::notes::{Author, NoteRepo, NoteRow};

use super::SqlRepos;
use crate::columns::{at, chosen, first, maybe_parsed, number, parsed, saved, time, word};

macro_rules! notes {
    ($rest:literal) => {
        concat!(
            "SELECT n.note_id, n.person_id, n.studio_id, n.body, n.audience, n.sensitive, n.pinned,
               n.author_id, n.created_at, n.version,
               trim(coalesce(a.given_name, '') || ' ' || coalesce(a.family_name, '')) AS author
             FROM notes AS n LEFT JOIN people AS a ON a.person_id = n.author_id ",
            $rest
        )
    };
}

fn note(row: &dyn Row) -> Result<NoteRow, DbFault> {
    let name = row.text("author")?;
    Ok(NoteRow {
        id: parsed(row, "note_id")?,
        person: parsed(row, "person_id")?,
        studio: parsed(row, "studio_id")?,
        body: row.text("body")?,
        audience: chosen(row, "audience")?,
        sensitive: row.int("sensitive")? == 1,
        pinned: row.int("pinned")? == 1,
        author: maybe_parsed(row, "author_id")?.map(|person| Author { person, name }),
        written_at: time(row, "created_at")?,
        version: number(row, "version")?,
    })
}

impl<S: Sql> NoteRepo for SqlRepos<'_, S> {
    fn about(&self, person: &Id<Person>, most: u32) -> Result<Vec<NoteRow>, DbFault> {
        self.0.rows(
            notes!(
                "WHERE n.person_id = ?
                 ORDER BY n.pinned DESC, n.created_at DESC, n.note_id DESC LIMIT ?"
            ),
            &[person.as_str().into(), i64::from(most).into()],
            note,
        )
    }

    fn pinned(&self, session: &Id<Session>) -> Result<Vec<NoteRow>, DbFault> {
        self.0.rows(
            notes!(
                "WHERE n.pinned = 1
                   AND n.person_id IN (SELECT person_id FROM bookings WHERE session_id = ?)
                 ORDER BY n.created_at DESC, n.note_id DESC"
            ),
            &[session.as_str().into()],
            note,
        )
    }

    fn get(&self, id: &Id<Note>) -> Result<Option<NoteRow>, DbFault> {
        let found = self
            .0
            .rows(notes!("WHERE n.note_id = ?"), &[id.as_str().into()], note)?;
        Ok(first(found))
    }

    fn add(&self, row: &NoteRow) -> Result<(), DbFault> {
        let author = row.author.as_ref().map(|author| author.person.as_str());
        self.0.run(
            "INSERT INTO notes (note_id, person_id, studio_id, body, audience, sensitive, pinned,
               author_id, created_at, version)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, 1)",
            &[
                row.id.as_str().into(),
                row.person.as_str().into(),
                row.studio.as_str().into(),
                row.body.as_str().into(),
                word(&row.audience)?,
                i64::from(row.sensitive).into(),
                i64::from(row.pinned).into(),
                author.into(),
                at(row.written_at),
            ],
        )?;
        Ok(())
    }

    fn change(&self, row: &NoteRow) -> Result<Saved, DbFault> {
        let changed = self.0.run(
            "UPDATE notes SET body = ?, audience = ?, sensitive = ?, pinned = ?,
               version = version + 1
             WHERE note_id = ? AND version = ?",
            &[
                row.body.as_str().into(),
                word(&row.audience)?,
                i64::from(row.sensitive).into(),
                i64::from(row.pinned).into(),
                row.id.as_str().into(),
                i64::from(row.version).into(),
            ],
        )?;
        Ok(saved(changed))
    }

    fn remove(&self, id: &Id<Note>) -> Result<(), DbFault> {
        self.0
            .run("DELETE FROM notes WHERE note_id = ?", &[id.as_str().into()])?;
        Ok(())
    }
}
