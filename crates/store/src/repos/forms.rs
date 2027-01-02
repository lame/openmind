//! Forms, who has to fill them in, and what was signed.

use std::collections::BTreeSet;

use jiff::Timestamp;
use openmind_core::id::{ClientForm, FormAnswer, Id, Person, Service, Session, StoredFile};
use openmind_ports::database::{DbFault, Row, Sql, SqlValue};
use openmind_ports::repos::Saved;
use openmind_ports::repos::forms::{
    AnswerRow, AskedRow, EditionRow, FormRepo, FormRow, Published, SignedHow, SignedRow,
};

use openmind_ports::repos::media::FileRow;

use super::SqlRepos;
use super::media::plain_file;
use crate::columns::{
    as_json, at, chosen, first, json, maybe_at, maybe_parsed, maybe_time, number, parsed, saved,
    time, word,
};

/// The forms `f`, in edition `e`, that the person of booking `b` has yet to fill in for session
/// `s`, which is not over. The time it is now is `?1`.
macro_rules! asked {
    () => {
        "bookings AS b JOIN sessions AS s USING (session_id)
         JOIN forms AS f ON f.archived_at IS NULL AND f.edition IS NOT NULL
           AND (f.for_everything = 1 OR EXISTS (SELECT 1 FROM service_forms AS x
             WHERE x.service_id = s.service_id AND x.form_id = f.form_id))
         JOIN form_editions AS e ON e.form_id = f.form_id AND e.edition = f.edition
           AND (e.valid_days IS NULL OR s.starts_at < ?1 + e.valid_days * 86400000)
           AND NOT EXISTS (SELECT 1 FROM form_answers AS a
             WHERE a.person_id = b.person_id AND a.form_id = f.form_id
               AND a.edition >= f.counts_from
               AND (a.expires_at IS NULL OR a.expires_at > s.starts_at))
         WHERE s.ends_at > ?1 AND "
    };
}

macro_rules! signed {
    () => {
        "SELECT a.*, f.kind, e.body_json, a.edition >= f.counts_from AND f.archived_at IS NULL
           AS is_current,
           (SELECT count(*) FROM form_pages WHERE form_answer_id = a.form_answer_id) AS pages
         FROM form_answers AS a JOIN forms AS f USING (form_id)
         JOIN form_editions AS e ON e.form_id = a.form_id AND e.edition = a.edition "
    };
}

fn count(row: &dyn Row, column: &'static str) -> Result<Option<u32>, DbFault> {
    let found = row.maybe_int(column)?;
    let read = |number: i64| u32::try_from(number).map_err(|_| DbFault::Corrupt { column });
    found.map(read).transpose()
}

fn form(row: &dyn Row) -> Result<FormRow, DbFault> {
    let published = count(row, "edition")?.zip(count(row, "counts_from")?);
    Ok(FormRow {
        id: parsed(row, "form_id")?,
        kind: chosen(row, "kind")?,
        name: row.text("name")?,
        for_everything: row.int("for_everything")? == 1,
        published: published.map(|(edition, counts_from)| Published {
            edition,
            counts_from,
        }),
        version: number(row, "version")?,
    })
}

fn edition(row: &dyn Row) -> Result<EditionRow, DbFault> {
    let column = "valid_days";
    let days = row.maybe_int(column)?;
    let days = days.map(|days| u16::try_from(days).map_err(|_| DbFault::Corrupt { column }));
    Ok(EditionRow {
        form: parsed(row, "form_id")?,
        edition: number(row, "edition")?,
        body: json(row, "body_json")?,
        valid_days: days.transpose()?,
    })
}

fn signed(row: &dyn Row) -> Result<SignedRow, DbFault> {
    let here = maybe_parsed(row, "signed_by")?.map(SignedHow::Here);
    let how = match here {
        Some(how) => how,
        None => SignedHow::OnPaper(parsed(row, "noted_by")?),
    };
    Ok(SignedRow {
        answer: AnswerRow {
            id: parsed(row, "form_answer_id")?,
            form: parsed(row, "form_id")?,
            edition: number(row, "edition")?,
            person: parsed(row, "person_id")?,
            how,
            answers: row.maybe_text("answers_sealed")?,
            signed_name: row.maybe_text("signed_name")?,
            signed_at: time(row, "signed_at")?,
            expires_at: maybe_time(row, "expires_at")?,
        },
        kind: chosen(row, "kind")?,
        body: json(row, "body_json")?,
        is_current: row.maybe_int("is_current")? == Some(1),
        pages: number(row, "pages")?,
    })
}

fn maybe_number(number: Option<impl Into<i64>>) -> SqlValue {
    number.map_or(SqlValue::Null, |number| SqlValue::Int(number.into()))
}

fn maybe_text(text: Option<&str>) -> SqlValue {
    text.map_or(SqlValue::Null, SqlValue::from)
}

impl<S: Sql> FormRepo for SqlRepos<'_, S> {
    fn forms(&self) -> Result<Vec<FormRow>, DbFault> {
        self.0.rows(
            "SELECT * FROM forms WHERE archived_at IS NULL ORDER BY name COLLATE NOCASE, form_id",
            &[],
            form,
        )
    }

    fn form_services(&self, form: &Id<ClientForm>) -> Result<Vec<Id<Service>>, DbFault> {
        self.0.rows(
            "SELECT service_id FROM service_forms JOIN services USING (service_id)
             WHERE form_id = ? AND archived_at IS NULL ORDER BY service_id",
            &[form.as_str().into()],
            |row| parsed(row, "service_id"),
        )
    }

    fn latest_edition(&self, form: &Id<ClientForm>) -> Result<Option<EditionRow>, DbFault> {
        let rows = self.0.rows(
            "SELECT * FROM form_editions WHERE form_id = ? ORDER BY edition DESC LIMIT 1",
            &[form.as_str().into()],
            edition,
        )?;
        Ok(first(rows))
    }

    fn edition(&self, form: &Id<ClientForm>, number: u32) -> Result<Option<EditionRow>, DbFault> {
        let rows = self.0.rows(
            "SELECT * FROM form_editions WHERE form_id = ? AND edition = ?",
            &[form.as_str().into(), i64::from(number).into()],
            edition,
        )?;
        Ok(first(rows))
    }

    fn add_form(&self, form: &FormRow, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO forms (form_id, kind, name, for_everything, version, created_at)
             VALUES (?, ?, ?, ?, ?, ?)",
            &[
                form.id.as_str().into(),
                word(&form.kind)?,
                form.name.as_str().into(),
                i64::from(form.for_everything).into(),
                i64::from(form.version).into(),
                at(now),
            ],
        )?;
        Ok(())
    }

    fn change_form(&self, form: &FormRow) -> Result<Saved, DbFault> {
        let changed = self.0.run(
            "UPDATE forms SET name = ?, for_everything = ?, edition = ?, counts_from = ?,
               version = version + 1
             WHERE form_id = ? AND version = ? AND archived_at IS NULL",
            &[
                form.name.as_str().into(),
                i64::from(form.for_everything).into(),
                maybe_number(form.published.map(|one| one.edition)),
                maybe_number(form.published.map(|one| one.counts_from)),
                form.id.as_str().into(),
                i64::from(form.version).into(),
            ],
        )?;
        Ok(saved(changed))
    }

    fn keep_draft(&self, draft: &EditionRow) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO form_editions (form_id, edition, body_json, valid_days)
             VALUES (?, ?, ?, ?)
             ON CONFLICT (form_id, edition) DO UPDATE
               SET body_json = excluded.body_json, valid_days = excluded.valid_days
               WHERE published_at IS NULL",
            &[
                draft.form.as_str().into(),
                i64::from(draft.edition).into(),
                as_json(&draft.body)?,
                maybe_number(draft.valid_days),
            ],
        )?;
        Ok(())
    }

    fn publish_edition(
        &self,
        form: &Id<ClientForm>,
        edition: u32,
        now: Timestamp,
    ) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE form_editions SET published_at = ? WHERE form_id = ? AND edition = ?",
            &[at(now), form.as_str().into(), i64::from(edition).into()],
        )?;
        Ok(())
    }

    fn set_form_services(
        &self,
        form: &Id<ClientForm>,
        services: &BTreeSet<Id<Service>>,
    ) -> Result<(), DbFault> {
        self.0.run(
            "DELETE FROM service_forms WHERE form_id = ?",
            &[form.as_str().into()],
        )?;
        for service in services {
            self.0.run(
                "INSERT INTO service_forms (service_id, form_id) VALUES (?, ?)",
                &[service.as_str().into(), form.as_str().into()],
            )?;
        }
        Ok(())
    }

    fn archive_form(&self, form: &Id<ClientForm>, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE forms SET archived_at = ? WHERE form_id = ?",
            &[at(now), form.as_str().into()],
        )?;
        Ok(())
    }

    fn asked_of(&self, person: &Id<Person>, now: Timestamp) -> Result<Vec<AskedRow>, DbFault> {
        self.0.rows(
            concat!(
                "SELECT e.*, f.kind, min(s.starts_at) AS before FROM ",
                asked!(),
                "b.person_id = ?2 AND b.state IN ('held', 'offered', 'booked', 'attended')
                   AND (b.hold_expires_at IS NULL OR b.hold_expires_at > ?1)
                   AND s.state = 'open'
                 GROUP BY f.form_id ORDER BY before, f.form_id"
            ),
            &[at(now), person.as_str().into()],
            |row| {
                Ok(AskedRow {
                    kind: chosen(row, "kind")?,
                    edition: edition(row)?,
                    before: time(row, "before")?,
                })
            },
        )
    }

    fn unsigned(
        &self,
        session: &Id<Session>,
        now: Timestamp,
    ) -> Result<BTreeSet<Id<Person>>, DbFault> {
        let people = self.0.rows(
            concat!(
                "SELECT DISTINCT b.person_id FROM ",
                asked!(),
                "b.session_id = ?2"
            ),
            &[at(now), session.as_str().into()],
            |row| parsed(row, "person_id"),
        )?;
        Ok(people.into_iter().collect())
    }

    fn signed_by(&self, person: &Id<Person>, most: u32) -> Result<Vec<SignedRow>, DbFault> {
        self.0.rows(
            concat!(
                signed!(),
                "WHERE a.person_id = ? ORDER BY a.signed_at DESC, a.form_answer_id DESC LIMIT ?"
            ),
            &[person.as_str().into(), i64::from(most).into()],
            signed,
        )
    }

    fn signed(&self, id: &Id<FormAnswer>) -> Result<Option<SignedRow>, DbFault> {
        let rows = self.0.rows(
            concat!(signed!(), "WHERE a.form_answer_id = ?"),
            &[id.as_str().into()],
            signed,
        )?;
        Ok(first(rows))
    }

    fn count_signed(&self, person: &Id<Person>, since: Timestamp) -> Result<usize, DbFault> {
        let rows = self.0.rows(
            "SELECT count(*) AS n FROM form_answers WHERE person_id = ? AND signed_at > ?",
            &[person.as_str().into(), at(since)],
            |row| number(row, "n"),
        )?;
        Ok(first(rows).unwrap_or(0))
    }

    fn add_answer(&self, row: &AnswerRow) -> Result<(), DbFault> {
        let (signed_by, noted_by) = match &row.how {
            SignedHow::Here(person) => (Some(person), None),
            SignedHow::OnPaper(person) => (None, Some(person)),
        };
        self.0.run(
            "INSERT INTO form_answers (form_answer_id, form_id, edition, person_id, signed_by,
               noted_by, answers_sealed, signed_name, signed_at, expires_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                row.id.as_str().into(),
                row.form.as_str().into(),
                i64::from(row.edition).into(),
                row.person.as_str().into(),
                maybe_text(signed_by.map(Id::as_str)),
                maybe_text(noted_by.map(Id::as_str)),
                maybe_text(row.answers.as_deref()),
                maybe_text(row.signed_name.as_deref()),
                at(row.signed_at),
                maybe_at(row.expires_at),
            ],
        )?;
        Ok(())
    }

    fn unscanned(&self, person: &Id<Person>, now: Timestamp) -> Result<Vec<SignedRow>, DbFault> {
        self.0.rows(
            concat!(
                signed!(),
                "WHERE a.person_id = ? AND a.noted_by IS NOT NULL AND a.edition >= f.counts_from
                   AND f.archived_at IS NULL AND (a.expires_at IS NULL OR a.expires_at > ?)
                   AND NOT EXISTS (SELECT 1 FROM form_pages
                     WHERE form_answer_id = a.form_answer_id)
                 ORDER BY a.signed_at DESC, a.form_answer_id DESC"
            ),
            &[person.as_str().into(), at(now)],
            signed,
        )
    }

    fn pages(&self, id: &Id<FormAnswer>) -> Result<Vec<FileRow>, DbFault> {
        self.0.rows(
            "SELECT files.* FROM form_pages JOIN files ON files.file_id = page_file_id
             WHERE form_answer_id = ? ORDER BY place",
            &[id.as_str().into()],
            plain_file,
        )
    }

    fn add_page(&self, answer: &AnswerRow, file: &FileRow, now: Timestamp) -> Result<(), DbFault> {
        self.add_file(file, Some(&answer.person), now)?;
        self.0.run(
            "INSERT INTO form_pages (form_answer_id, place, page_file_id)
             SELECT ?1, coalesce(max(place), 0) + 1, ?2 FROM form_pages WHERE form_answer_id = ?1",
            &[answer.id.as_str().into(), file.id.as_str().into()],
        )?;
        Ok(())
    }

    fn replace_page(
        &self,
        before: &Id<StoredFile>,
        answer: &AnswerRow,
        file: &FileRow,
        now: Timestamp,
    ) -> Result<(), DbFault> {
        self.add_file(file, Some(&answer.person), now)?;
        let before = before.as_str();
        self.0.run(
            "UPDATE form_pages SET page_file_id = ? WHERE page_file_id = ? AND form_answer_id = ?",
            &[
                file.id.as_str().into(),
                before.into(),
                answer.id.as_str().into(),
            ],
        )?;
        self.0
            .run("DELETE FROM files WHERE file_id = ?", &[before.into()])?;
        Ok(())
    }

    fn remove_answer(&self, id: &Id<FormAnswer>) -> Result<(), DbFault> {
        self.remove_pages(id)?;
        self.0.run(
            "DELETE FROM form_answers WHERE form_answer_id = ?",
            &[id.as_str().into()],
        )?;
        Ok(())
    }

    fn remove_pages(&self, id: &Id<FormAnswer>) -> Result<(), DbFault> {
        // The pages themselves go along.
        self.0.run(
            "DELETE FROM files WHERE file_id IN (
               SELECT page_file_id FROM form_pages WHERE form_answer_id = ?)",
            &[id.as_str().into()],
        )?;
        Ok(())
    }

    fn teaches(
        &self,
        instructor: &Id<Person>,
        client: &Id<Person>,
        since: Timestamp,
    ) -> Result<bool, DbFault> {
        let found = self.0.rows(
            "SELECT 1 AS n FROM bookings AS b JOIN sessions AS s USING (session_id)
             JOIN session_staff AS t USING (session_id)
             WHERE b.person_id = ? AND b.state IN ('held', 'offered', 'booked', 'attended')
               AND s.state <> 'cancelled' AND s.ends_at > ?
               AND t.person_id = ? AND t.duty = 'lead' LIMIT 1",
            &[
                client.as_str().into(),
                at(since),
                instructor.as_str().into(),
            ],
            |row| row.int("n"),
        )?;
        Ok(!found.is_empty())
    }
}
