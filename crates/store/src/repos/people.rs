//! People, how to reach them, and their roles.

use jiff::Timestamp;
use openmind_core::access::{Role, RoleAt, Scope};
use openmind_core::contact::Email;
use openmind_core::id::{Id, Person, RoleGrant};
use openmind_core::locale::Locale;
use openmind_ports::database::{DbFault, Sql};
use openmind_ports::repos::people::{
    Mailbox, NewEmail, NewPerson, PeopleRepo, PersonName, SignsIn,
};

use super::SqlRepos;
use crate::columns::{at, chosen, first, maybe_at, maybe_parsed, parsed, word};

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
        Ok(())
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
            "UPDATE people SET given_name = ?, family_name = ?, updated_at = ? WHERE person_id = ?",
            &[
                name.given.as_str().into(),
                name.family.as_str().into(),
                at(now),
                person.as_str().into(),
            ],
        )?;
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
        Ok(())
    }

    fn who_signs_in(&self, email: &Email) -> Result<Option<Id<Person>>, DbFault> {
        // A child has a guardian and never signs in.
        let found = self.0.rows(
            "SELECT person_id FROM contact_points JOIN people USING (person_id)
             WHERE kind = 'email' AND value = ? AND state = 'active' AND (sign_in = 1
               OR NOT EXISTS (SELECT 1 FROM guardianships WHERE dependent_id = person_id))
             ORDER BY sign_in DESC, is_primary DESC, created_at, person_id LIMIT 1",
            &[email.as_str().into()],
            |row| parsed(row, "person_id"),
        )?;
        Ok(first(found))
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
            "SELECT role, studio_id FROM role_grants
             WHERE person_id = ? AND revoked_at IS NULL ORDER BY role_grant_id",
            &[person.as_str().into()],
            |row| {
                Ok(RoleAt {
                    role: chosen(row, "role")?,
                    at: maybe_parsed(row, "studio_id")?.map_or(Scope::Company, Scope::Studio),
                })
            },
        )
    }

    fn add_company_role(
        &self,
        id: &Id<RoleGrant>,
        person: &Id<Person>,
        role: Role,
        now: Timestamp,
    ) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO role_grants (role_grant_id, person_id, role, granted_at)
             VALUES (?, ?, ?, ?)",
            &[
                id.as_str().into(),
                person.as_str().into(),
                word(&role)?,
                at(now),
            ],
        )?;
        Ok(())
    }
}
