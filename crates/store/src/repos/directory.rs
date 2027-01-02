//! The people a company knows, as its staff look them up and keep them.

use std::collections::BTreeMap;
use std::str::FromStr;

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::id::{ContactPoint, Id, Merchant, Person, Tag};
use openmind_core::locale::Locale;
use openmind_ports::database::{DbFault, Row, Sql, SqlValue};
use openmind_ports::repos::Saved;
use openmind_ports::repos::directory::{
    ContactRow, Details, DirectoryLine, DirectoryRepo, DirectoryRow, GuardianRow, Page, Presence,
    Reach, Whom, Written,
};
use openmind_ports::repos::people::PersonName;
use openmind_ports::two_texts;

use super::SqlRepos;
use crate::columns::{as_json, at, first, maybe_parsed, number, parsed, saved};

fn name(row: &dyn Row) -> Result<PersonName, DbFault> {
    Ok(PersonName {
        given: row.text("given_name")?,
        family: row.text("family_name")?,
    })
}

fn presence(row: &dyn Row) -> Result<Presence, DbFault> {
    match row.text("state")?.as_str() {
        "active" => Ok(Presence::Active),
        "archived" => Ok(Presence::Archived),
        _ => Err(DbFault::Corrupt { column: "state" }),
    }
}

fn line(row: &dyn Row) -> Result<DirectoryLine, DbFault> {
    let tags = row.maybe_text("tags")?.unwrap_or_default();
    let tags = tags.split(',').filter(|tag| !tag.is_empty());
    let tags: Result<Vec<_>, _> = tags.map(Id::from_str).collect();
    Ok(DirectoryLine {
        id: parsed(row, "person_id")?,
        name: name(row)?,
        email: maybe_parsed(row, "email")?,
        phone: maybe_parsed(row, "phone")?,
        tags: tags.map_err(|_| DbFault::Corrupt { column: "tags" })?,
        presence: presence(row)?,
        photo: maybe_parsed(row, "photo")?,
    })
}

/// What stands for a missing text.
fn or_null(text: &str) -> SqlValue {
    Some(text).filter(|text| !text.is_empty()).into()
}

fn parts(reach: &Reach) -> (&'static str, &str) {
    match reach {
        Reach::Email(email) => ("email", email.as_str()),
        Reach::Phone(phone) => ("phone", phone.as_str()),
    }
}

fn contact(row: &dyn Row) -> Result<ContactRow, DbFault> {
    let reach = match row.text("kind")?.as_str() {
        "email" => Reach::Email(parsed(row, "value")?),
        "phone" => Reach::Phone(parsed(row, "value")?),
        _ => return Err(DbFault::Corrupt { column: "kind" }),
    };
    Ok(ContactRow {
        id: parsed(row, "contact_point_id")?,
        reach,
        is_main: row.int("is_primary")? == 1,
        signs_in: row.int("sign_in")? == 1,
        is_proven: row.int("is_proven")? == 1,
        was_added_later: row.int("added_later")? == 1,
    })
}

fn guardian(row: &dyn Row) -> Result<GuardianRow, DbFault> {
    Ok(GuardianRow {
        guardian: parsed(row, "guardian_id")?,
        dependent: parsed(row, "dependent_id")?,
        name: name(row)?,
        can_book: row.int("can_book")? == 1,
        can_pay: row.int("can_pay")? == 1,
        with_role: row.int("with_role")? == 1,
    })
}

const CLIENT_OF: &str = "SELECT 1 AS n WHERE
  EXISTS (SELECT 1 FROM bookings AS b JOIN sessions USING (session_id) JOIN studios USING (studio_id)
    WHERE b.person_id = ?1 AND b.state <> 'cancelled' AND studios.merchant_id = ?2)
  OR EXISTS (SELECT 1 FROM appointment_requests AS r JOIN studios USING (studio_id)
    WHERE r.person_id = ?1 AND studios.merchant_id = ?2)
  OR EXISTS (SELECT 1 FROM entitlements
    WHERE person_id = ?1 AND merchant_id = ?2 AND state <> 'void')
  OR EXISTS (SELECT 1 FROM memberships WHERE person_id = ?1 AND merchant_id = ?2)
  OR EXISTS (SELECT 1 FROM past_visits AS v JOIN imports USING (import_id)
    WHERE v.person_id = ?1 AND imports.merchant_id = ?2 AND v.outcome <> 'cancelled')
  OR EXISTS (SELECT 1 FROM credit_moves WHERE person_id = ?1 AND merchant_id = ?2)
  OR EXISTS (SELECT 1 FROM payment_customers WHERE person_id = ?1 AND merchant_id = ?2)";

/// A class that is over counts for whoever was booked, also if nobody checked them in.
macro_rules! last_visits {
    ($people:literal) => {
        concat!(
            "SELECT person_id, max(on_day) AS last_on FROM (
               SELECT b.person_id, s.local_on AS on_day
               FROM bookings AS b JOIN sessions AS s USING (session_id)
               WHERE b.person_id IN (",
            $people,
            ") AND b.state IN ('attended', 'booked') AND s.ends_at <= ?2
                 AND s.state NOT IN ('draft', 'cancelled')
               UNION ALL SELECT person_id, on_day FROM past_visits
               WHERE person_id IN (",
            $people,
            ") AND on_day <= ?3 AND outcome IN ('attended', 'unknown')) AS came GROUP BY person_id"
        )
    };
}

const LAST_VISITS: &str = two_texts!(
    sqlite: last_visits!("SELECT value FROM json_each(?1)"),
    postgres: last_visits!("SELECT json_array_elements_text(?1::json)"),
);

/// They are few among many, so this begins with them.
macro_rules! staff {
    ($tags:literal) => {
        concat!(
            "SELECT p.person_id, p.given_name, p.family_name, p.state,
               (SELECT value FROM contact_points WHERE person_id = p.person_id AND kind = 'email'
                  AND is_primary = 1) AS email,
               (SELECT value FROM contact_points WHERE person_id = p.person_id AND kind = 'phone'
                  AND is_primary = 1) AS phone,
               (SELECT ",
            $tags,
            " FROM person_tags WHERE person_id = p.person_id)
                  AS tags,
               (SELECT photo_file_id FROM person_photos WHERE person_id = p.person_id) AS photo
             FROM people AS p WHERE p.state = 'active'
               AND p.person_id IN (SELECT person_id FROM role_grants WHERE revoked_at IS NULL)
               AND (?1 = '' OR (lower(p.family_name), lower(p.given_name), p.person_id)
                 > (SELECT lower(family_name), lower(given_name), person_id FROM people WHERE person_id = ?1))
             ORDER BY lower(p.family_name), lower(p.given_name), p.person_id LIMIT ?2"
        )
    };
}

const STAFF: &str = two_texts!(
    sqlite: staff!("group_concat(tag_id)"),
    postgres: staff!("string_agg(tag_id, ',')"),
);

/// Where the words with this start begin and end. Nothing for a start that was not given.
pub(super) fn range(start: Option<&String>) -> [SqlValue; 2] {
    let end = start.map(|start| format!("{start}{}", char::MAX));
    [start.map(String::as_str).into(), end.as_deref().into()]
}

impl<S: Sql> SqlRepos<'_, S> {
    /// One of the list, if they still come or once did.
    pub(super) fn line_of(&self, person: &Id<Person>) -> Result<Option<DirectoryLine>, DbFault> {
        let found = self.0.rows(
            "SELECT p.person_id, p.given_name, p.family_name, p.state,
               (SELECT value FROM contact_points WHERE person_id = p.person_id AND kind = 'email'
                  AND is_primary = 1) AS email,
               (SELECT value FROM contact_points WHERE person_id = p.person_id AND kind = 'phone'
                  AND is_primary = 1) AS phone,
               (SELECT group_concat(tag_id) FROM person_tags WHERE person_id = p.person_id)
                  AS tags,
               (SELECT photo_file_id FROM person_photos WHERE person_id = p.person_id) AS photo
             FROM people AS p WHERE p.person_id = ? AND p.state IN ('active', 'archived')",
            &[person.as_str().into()],
            line,
        )?;
        Ok(first(found))
    }

    /// Whoever works here.
    fn staff(&self, page: Page<'_>) -> Result<Vec<DirectoryLine>, DbFault> {
        self.0.rows(
            STAFF,
            &[
                page.after.map_or("", |after| after.as_str()).into(),
                i64::from(page.most).into(),
            ],
            line,
        )
    }
}

impl<S: Sql> DirectoryRepo for SqlRepos<'_, S> {
    fn list(&self, page: Page<'_>, whom: Whom) -> Result<Vec<DirectoryLine>, DbFault> {
        if whom == Whom::Staff {
            return self.staff(page);
        }
        // Two statements, so each one can start at its place in the index.
        let most = i64::from(page.most).into();
        let all = i64::from(whom == Whom::Everyone).into();
        match page.after {
            None => self.0.rows(
                "SELECT p.person_id, p.given_name, p.family_name, p.state,
               (SELECT value FROM contact_points WHERE person_id = p.person_id AND kind = 'email'
                  AND is_primary = 1) AS email,
               (SELECT value FROM contact_points WHERE person_id = p.person_id AND kind = 'phone'
                  AND is_primary = 1) AS phone,
               (SELECT group_concat(tag_id) FROM person_tags WHERE person_id = p.person_id)
                  AS tags,
               (SELECT photo_file_id FROM person_photos WHERE person_id = p.person_id) AS photo
                 FROM people AS p WHERE p.state = 'active' AND (?1 = 1 OR NOT EXISTS (
                   SELECT 1 FROM role_grants WHERE person_id = p.person_id AND revoked_at IS NULL))
                 ORDER BY p.family_name COLLATE NOCASE, p.given_name COLLATE NOCASE, p.person_id LIMIT ?2",
                &[all, most],
                line,
            ),
            Some(after) => self.0.rows(
                "SELECT p.person_id, p.given_name, p.family_name, p.state,
               (SELECT value FROM contact_points WHERE person_id = p.person_id AND kind = 'email'
                  AND is_primary = 1) AS email,
               (SELECT value FROM contact_points WHERE person_id = p.person_id AND kind = 'phone'
                  AND is_primary = 1) AS phone,
               (SELECT group_concat(tag_id) FROM person_tags WHERE person_id = p.person_id)
                  AS tags,
               (SELECT photo_file_id FROM person_photos WHERE person_id = p.person_id) AS photo
                 FROM people AS p WHERE p.state = 'active' AND
                (p.family_name COLLATE NOCASE, p.given_name COLLATE NOCASE, p.person_id)
                > (SELECT family_name, given_name, person_id FROM people WHERE person_id = ?1)
                 AND (?2 = 1 OR NOT EXISTS (
                   SELECT 1 FROM role_grants WHERE person_id = p.person_id AND revoked_at IS NULL))
                 ORDER BY p.family_name COLLATE NOCASE, p.given_name COLLATE NOCASE, p.person_id LIMIT ?3",
                &[after.as_str().into(), all, most],
                line,
            ),
        }
    }

    fn list_tagged(&self, tag: &Id<Tag>, page: Page<'_>) -> Result<Vec<DirectoryLine>, DbFault> {
        self.0.rows(
            "SELECT p.person_id, p.given_name, p.family_name, p.state,
               (SELECT value FROM contact_points WHERE person_id = p.person_id AND kind = 'email'
                  AND is_primary = 1) AS email,
               (SELECT value FROM contact_points WHERE person_id = p.person_id AND kind = 'phone'
                  AND is_primary = 1) AS phone,
               (SELECT group_concat(tag_id) FROM person_tags WHERE person_id = p.person_id)
                  AS tags,
               (SELECT photo_file_id FROM person_photos WHERE person_id = p.person_id) AS photo
             FROM person_tags AS t JOIN people AS p USING (person_id)
             WHERE t.tag_id = ?1 AND p.state = 'active' AND (?2 IS NULL OR
                (p.family_name COLLATE NOCASE, p.given_name COLLATE NOCASE, p.person_id)
                > (SELECT family_name, given_name, person_id FROM people WHERE person_id = ?2))
             ORDER BY p.family_name COLLATE NOCASE, p.given_name COLLATE NOCASE, p.person_id LIMIT ?3",
            &[
                tag.as_str().into(),
                page.after.map(Id::as_str).into(),
                i64::from(page.most).into(),
            ],
            line,
        )
    }

    fn find(&self, starts: &[String], most: u32) -> Result<Vec<DirectoryLine>, DbFault> {
        let ranges = (0..4_usize).flat_map(|place| range(starts.get(place)));
        let values: Vec<SqlValue> = ranges.chain([i64::from(most).into()]).collect();
        self.0.rows(
            "SELECT p.person_id, p.given_name, p.family_name, p.state,
               (SELECT value FROM contact_points WHERE person_id = p.person_id AND kind = 'email'
                  AND is_primary = 1) AS email,
               (SELECT value FROM contact_points WHERE person_id = p.person_id AND kind = 'phone'
                  AND is_primary = 1) AS phone,
               (SELECT group_concat(tag_id) FROM person_tags WHERE person_id = p.person_id)
                  AS tags,
               (SELECT photo_file_id FROM person_photos WHERE person_id = p.person_id) AS photo
             FROM (
               SELECT DISTINCT person_id FROM person_words AS w
               WHERE word >= ?1 AND word < ?2
                 AND (?3 IS NULL OR EXISTS (SELECT 1 FROM person_words
                   WHERE person_id = w.person_id AND word >= ?3 AND word < ?4))
                 AND (?5 IS NULL OR EXISTS (SELECT 1 FROM person_words
                   WHERE person_id = w.person_id AND word >= ?5 AND word < ?6))
                 AND (?7 IS NULL OR EXISTS (SELECT 1 FROM person_words
                   WHERE person_id = w.person_id AND word >= ?7 AND word < ?8))
               LIMIT ?9) JOIN people AS p USING (person_id)
             ORDER BY p.state, p.family_name COLLATE NOCASE, p.given_name COLLATE NOCASE,
               p.person_id",
            &values,
            line,
        )
    }

    fn last_visits(
        &self,
        people: &[Id<Person>],
        now: Timestamp,
        today: Date,
    ) -> Result<BTreeMap<Id<Person>, Date>, DbFault> {
        let found = self.0.rows(
            LAST_VISITS,
            &[as_json(people)?, at(now), today.to_string().as_str().into()],
            |row| Ok((parsed(row, "person_id")?, parsed(row, "last_on")?)),
        )?;
        Ok(found.into_iter().collect())
    }

    fn get(&self, person: &Id<Person>) -> Result<Option<DirectoryRow>, DbFault> {
        let found = self.0.rows(
            "SELECT person_id, given_name, family_name, pronouns, born_on, locale, state, version
             FROM people WHERE person_id = ? AND state IN ('active', 'archived')",
            &[person.as_str().into()],
            |row| {
                Ok(DirectoryRow {
                    id: parsed(row, "person_id")?,
                    details: Details {
                        name: name(row)?,
                        pronouns: row.maybe_text("pronouns")?.unwrap_or_default(),
                        born_on: maybe_parsed(row, "born_on")?,
                        locale: maybe_parsed(row, "locale")?,
                    },
                    presence: presence(row)?,
                    version: number(row, "version")?,
                })
            },
        )?;
        Ok(first(found))
    }

    fn add(&self, person: &Id<Person>, new: &Details, now: Timestamp) -> Result<(), DbFault> {
        let born_on = new.born_on.as_ref().map(Date::to_string);
        self.0.run(
            "INSERT INTO people (person_id, given_name, family_name, pronouns, born_on, locale,
               state, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, 'active', ?, ?)",
            &[
                person.as_str().into(),
                new.name.given.as_str().into(),
                new.name.family.as_str().into(),
                or_null(&new.pronouns),
                born_on.as_deref().into(),
                new.locale.as_ref().map(Locale::as_str).into(),
                at(now),
                at(now),
            ],
        )?;
        self.keep_words(person)
    }

    fn change(&self, person: &DirectoryRow, now: Timestamp) -> Result<Saved, DbFault> {
        let details = &person.details;
        let born_on = details.born_on.as_ref().map(Date::to_string);
        let changed = self.0.run(
            "UPDATE people SET given_name = ?, family_name = ?, pronouns = ?, born_on = ?,
               locale = ?, updated_at = ?, version = version + 1
             WHERE person_id = ? AND version = ?",
            &[
                details.name.given.as_str().into(),
                details.name.family.as_str().into(),
                or_null(&details.pronouns),
                born_on.as_deref().into(),
                details.locale.as_ref().map(Locale::as_str).into(),
                at(now),
                person.id.as_str().into(),
                i64::from(person.version).into(),
            ],
        )?;
        self.keep_words(&person.id)?;
        Ok(saved(changed))
    }

    fn set_presence(
        &self,
        person: &Id<Person>,
        presence: Presence,
        now: Timestamp,
    ) -> Result<(), DbFault> {
        let state = match presence {
            Presence::Active => "active",
            Presence::Archived => "archived",
        };
        self.0.run(
            "UPDATE people SET state = ?, updated_at = ? WHERE person_id = ?",
            &[state.into(), at(now), person.as_str().into()],
        )?;
        Ok(())
    }

    fn contacts(&self, person: &Id<Person>) -> Result<Vec<ContactRow>, DbFault> {
        self.0.rows(
            "SELECT contact_point_id, kind, value, is_primary, sign_in, added_later,
               verified_at IS NOT NULL AS is_proven FROM contact_points
             WHERE person_id = ? ORDER BY kind, is_primary DESC, contact_point_id",
            &[person.as_str().into()],
            contact,
        )
    }

    fn add_contact(
        &self,
        person: &Id<Person>,
        id: &Id<ContactPoint>,
        reach: &Reach,
        written: Written,
    ) -> Result<(), DbFault> {
        let (kind, value) = parts(reach);
        self.0.run(
            "INSERT INTO contact_points (contact_point_id, person_id, kind, value, added_later,
               is_primary)
             VALUES (?1, ?2, ?3, ?4, ?5, NOT EXISTS (
               SELECT 1 FROM contact_points
               WHERE person_id = ?2 AND kind = ?3 AND is_primary = 1))",
            &[
                id.as_str().into(),
                person.as_str().into(),
                kind.into(),
                value.into(),
                i64::from(written == Written::Later).into(),
            ],
        )?;
        self.keep_words(person)
    }

    fn remove_contact(&self, person: &Id<Person>, contact: &ContactRow) -> Result<(), DbFault> {
        self.0.run(
            "DELETE FROM contact_points WHERE contact_point_id = ?",
            &[contact.id.as_str().into()],
        )?;
        if contact.is_main {
            let (kind, _) = parts(&contact.reach);
            self.0.run(
                "UPDATE contact_points SET is_primary = 1 WHERE contact_point_id = (
                   SELECT contact_point_id FROM contact_points WHERE person_id = ? AND kind = ?
                   ORDER BY sign_in DESC, contact_point_id LIMIT 1)",
                &[person.as_str().into(), kind.into()],
            )?;
        }
        self.keep_words(person)
    }

    fn is_client_of(&self, person: &Id<Person>, merchant: &Id<Merchant>) -> Result<bool, DbFault> {
        let who = [person.as_str().into(), merchant.as_str().into()];
        let found = self.0.rows(CLIENT_OF, &who, |row| row.int("n"))?;
        Ok(!found.is_empty())
    }

    fn let_in(&self, person: &Id<Person>, id: &Id<ContactPoint>) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE contact_points SET added_later = 0 WHERE person_id = ? AND contact_point_id = ?",
            &[person.as_str().into(), id.as_str().into()],
        )?;
        Ok(())
    }

    fn close_emails(
        &self,
        person: &Id<Person>,
        but: Option<&Id<ContactPoint>>,
    ) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE contact_points SET sign_in = 0, verified_at = NULL, added_later = 1
             WHERE person_id = ? AND kind = 'email' AND contact_point_id IS NOT ?",
            &[person.as_str().into(), but.map(Id::as_str).into()],
        )?;
        Ok(())
    }

    fn make_main(&self, person: &Id<Person>, contact: &ContactRow) -> Result<(), DbFault> {
        let (kind, _) = parts(&contact.reach);
        // One after the other, because two main ones are refused even for a moment.
        self.0.run(
            "UPDATE contact_points SET is_primary = 0 WHERE person_id = ? AND kind = ?",
            &[person.as_str().into(), kind.into()],
        )?;
        self.0.run(
            "UPDATE contact_points SET is_primary = 1 WHERE contact_point_id = ?",
            &[contact.id.as_str().into()],
        )?;
        Ok(())
    }

    fn guardians(&self, dependent: &Id<Person>) -> Result<Vec<GuardianRow>, DbFault> {
        self.0.rows(
            "SELECT guardian_id, dependent_id, can_book, can_pay, with_role, given_name, family_name
             FROM guardianships JOIN people ON person_id = guardian_id
             WHERE dependent_id = ? ORDER BY guardian_id",
            &[dependent.as_str().into()],
            guardian,
        )
    }

    fn dependents(&self, of: &Id<Person>) -> Result<Vec<GuardianRow>, DbFault> {
        self.0.rows(
            "SELECT guardian_id, dependent_id, can_book, can_pay, with_role, given_name, family_name
             FROM guardianships JOIN people ON person_id = dependent_id
             WHERE guardian_id = ? ORDER BY dependent_id",
            &[of.as_str().into()],
            guardian,
        )
    }

    fn set_guardian(&self, row: &GuardianRow) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO guardianships (guardian_id, dependent_id, can_book, can_pay, with_role)
             VALUES (?, ?, ?, ?, ?)
             ON CONFLICT DO UPDATE SET can_book = excluded.can_book, can_pay = excluded.can_pay",
            &[
                row.guardian.as_str().into(),
                row.dependent.as_str().into(),
                i64::from(row.can_book).into(),
                i64::from(row.can_pay).into(),
                i64::from(row.with_role).into(),
            ],
        )?;
        Ok(())
    }

    fn remove_guardian(
        &self,
        guardian: &Id<Person>,
        dependent: &Id<Person>,
    ) -> Result<u64, DbFault> {
        self.0.run(
            "DELETE FROM guardianships WHERE guardian_id = ? AND dependent_id = ?",
            &[guardian.as_str().into(), dependent.as_str().into()],
        )
    }
}
