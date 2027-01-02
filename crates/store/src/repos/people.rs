//! People, how to reach them, and their roles.

use jiff::Timestamp;
use openmind_core::access::RoleAt;
use openmind_core::contact::Email;
use openmind_core::id::{Id, Person};
use openmind_core::locale::Locale;
use openmind_ports::database::{DbFault, Sql};
use openmind_ports::repos::people::{
    Mailbox, NewEmail, NewPerson, PeopleRepo, PersonName, SignsIn,
};

use super::SqlRepos;
use super::saved_cards::{is_shut, works_here};
use super::team::role_at;
use crate::columns::{at, first, maybe_at, maybe_parsed, parsed};

impl<S: Sql> PeopleRepo for SqlRepos<'_, S> {
    fn add(&self, person: &NewPerson, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO people
             (person_id, given_name, family_name, locale, state, created_at, updated_at)
             VALUES (?, ?, ?, ?, 'active', ?, ?)",
            &[
                person.id.as_str().into(),
                person.name.given.as_str().into(),
                person.name.family.as_str().into(),
                person.locale.as_ref().map(Locale::as_str).into(),
                at(now),
                at(now),
            ],
        )?;
        self.keep_words(&person.id)
    }

    fn name(&self, person: &Id<Person>) -> Result<Option<PersonName>, DbFault> {
        let found = self.0.rows(
            "SELECT given_name, family_name FROM people WHERE person_id = ?",
            &[person.as_str().into()],
            |row| {
                Ok(PersonName {
                    given: row.text("given_name")?,
                    family: row.text("family_name")?,
                })
            },
        )?;
        Ok(first(found))
    }

    fn rename(
        &self,
        person: &Id<Person>,
        name: &PersonName,
        now: Timestamp,
    ) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE people SET given_name = ?, family_name = ?, updated_at = ?,
               version = version + 1
             WHERE person_id = ?",
            &[
                name.given.as_str().into(),
                name.family.as_str().into(),
                at(now),
                person.as_str().into(),
            ],
        )?;
        self.keep_words(person)
    }

    fn set_language(
        &self,
        person: &Id<Person>,
        language: &Locale,
        now: Timestamp,
    ) -> Result<(), DbFault> {
        let sql = "UPDATE people SET locale = ?, updated_at = ?, version = version + 1
                   WHERE person_id = ?";
        let values = [language.as_str().into(), at(now), person.as_str().into()];
        self.0.run(sql, &values)?;
        Ok(())
    }

    fn mailbox(&self, person: &Id<Person>) -> Result<Option<Mailbox>, DbFault> {
        let found = self.0.rows(
            "SELECT value, locale FROM contact_points JOIN people USING (person_id)
             WHERE person_id = ? AND kind = 'email' AND state = 'active'
             ORDER BY is_primary DESC, sign_in DESC LIMIT 1",
            &[person.as_str().into()],
            |row| {
                Ok(Mailbox {
                    email: parsed(row, "value")?,
                    language: maybe_parsed(row, "locale")?,
                })
            },
        )?;
        Ok(first(found))
    }

    fn add_email(&self, new: &NewEmail) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO contact_points
             (contact_point_id, person_id, kind, value, sign_in, is_primary, verified_at)
             VALUES (?1, ?2, 'email', ?3, ?4, NOT EXISTS (
               SELECT 1 FROM contact_points
               WHERE person_id = ?2 AND kind = 'email' AND is_primary = 1), ?5)",
            &[
                new.id.as_str().into(),
                new.person.as_str().into(),
                new.email.as_str().into(),
                i64::from(new.signs_in == SignsIn::Yes).into(),
                maybe_at(new.verified_at),
            ],
        )?;
        self.keep_words(&new.person)
    }

    fn who_signs_in(&self, email: &Email) -> Result<Option<Id<Person>>, DbFault> {
        // A child has a guardian and never signs in, unless they work here. An address that staff
        // wrote down counts only until the person has one that is proven, or staff could sign in as
        // anyone. One that was written down later counts only while there is neither a card, nor an
        // answer to a form, nor the scan of one, nor a role.
        let sql = concat!(
            "SELECT person_id FROM contact_points JOIN people USING (person_id)
             WHERE kind = 'email' AND value = ? AND state = 'active' AND (sign_in = 1
               OR (NOT EXISTS (SELECT 1 FROM guardianships WHERE dependent_id = person_id) OR ",
            works_here!("people.person_id"),
            ")
               AND NOT EXISTS (SELECT 1 FROM contact_points AS proven
                 WHERE proven.person_id = people.person_id AND proven.sign_in = 1)
               AND (added_later = 0 OR NOT ",
            is_shut!("people.person_id"),
            "))
             ORDER BY sign_in DESC, ",
            works_here!("people.person_id"),
            " DESC, is_primary DESC, created_at, person_id LIMIT 1"
        );
        let found = self.0.rows(sql, &[email.as_str().into()], |row| {
            parsed(row, "person_id")
        })?;
        Ok(first(found))
    }

    fn is_proven_by_another(&self, person: &Id<Person>, email: &Email) -> Result<bool, DbFault> {
        let sql = "SELECT 1 AS n FROM contact_points
                   WHERE kind = 'email' AND value = ? AND sign_in = 1 AND person_id <> ?";
        let values = [email.as_str().into(), person.as_str().into()];
        Ok(!self.0.rows(sql, &values, |row| row.int("n"))?.is_empty())
    }

    fn is_shut(&self, person: &Id<Person>) -> Result<bool, DbFault> {
        let sql = concat!("SELECT 1 AS n WHERE ", is_shut!("?1"));
        let who = [person.as_str().into()];
        Ok(!self.0.rows(sql, &who, |row| row.int("n"))?.is_empty())
    }

    fn waits_for_studio(&self, email: &Email) -> Result<bool, DbFault> {
        let sql = concat!(
            "SELECT 1 AS n FROM contact_points JOIN people USING (person_id)
             WHERE kind = 'email' AND value = ? AND state = 'active' AND sign_in = 0
               AND added_later = 1
               AND (NOT EXISTS (SELECT 1 FROM guardianships WHERE dependent_id = person_id) OR ",
            works_here!("people.person_id"),
            ")
               AND NOT EXISTS (SELECT 1 FROM contact_points AS proven
                 WHERE proven.person_id = people.person_id AND proven.sign_in = 1)
               AND ",
            is_shut!("people.person_id"),
            " LIMIT 1"
        );
        let value = [email.as_str().into()];
        Ok(!self.0.rows(sql, &value, |row| row.int("n"))?.is_empty())
    }

    fn confirm_email(
        &self,
        person: &Id<Person>,
        email: &Email,
        now: Timestamp,
    ) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE contact_points SET sign_in = 1, verified_at = ?
             WHERE person_id = ? AND kind = 'email' AND value = ?",
            &[at(now), person.as_str().into(), email.as_str().into()],
        )?;
        Ok(())
    }

    fn roles(&self, person: &Id<Person>) -> Result<Vec<RoleAt>, DbFault> {
        self.0.rows(
            "SELECT role, custom_role_id, studio_id, name AS role_name, permissions_json
             FROM role_grants LEFT JOIN custom_roles USING (custom_role_id)
             WHERE person_id = ? AND revoked_at IS NULL ORDER BY role_grant_id",
            &[person.as_str().into()],
            |row| role_at(row),
        )
    }

    fn is_active(&self, person: &Id<Person>) -> Result<bool, DbFault> {
        let found = self.0.rows(
            "SELECT 1 AS n FROM people WHERE person_id = ? AND state = 'active'",
            &[person.as_str().into()],
            |row| row.int("n"),
        )?;
        Ok(!found.is_empty())
    }
}
