//! Who agreed to get marketing email.

use jiff::Timestamp;
use openmind_core::consent::Consent;
use openmind_core::contact::Email;
use openmind_core::id::{Id, Person};
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::consents::ConsentRepo;

use super::SqlRepos;
use crate::columns::{at, chosen, first, parsed, time, word};

fn consent(row: &dyn Row) -> Result<Consent, DbFault> {
    Ok(Consent {
        state: chosen(row, "state")?,
        evidence: chosen(row, "evidence")?,
        at: time(row, "at")?,
    })
}

impl<S: Sql> ConsentRepo for SqlRepos<'_, S> {
    fn marketing_email(&self, person: &Id<Person>) -> Result<Option<Consent>, DbFault> {
        let found = self.0.rows(
            "SELECT state, evidence, at FROM consents
             WHERE person_id = ? AND channel = 'email' AND purpose = 'marketing'",
            &[person.as_str().into()],
            consent,
        )?;
        Ok(first(found))
    }

    fn set_marketing_email(&self, person: &Id<Person>, consent: &Consent) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO consents (person_id, channel, purpose, state, evidence, at)
             VALUES (?, 'email', 'marketing', ?, ?, ?)
             ON CONFLICT (person_id, channel, purpose) DO UPDATE SET
               state = excluded.state, evidence = excluded.evidence, at = excluded.at",
            &[
                person.as_str().into(),
                word(&consent.state)?,
                word(&consent.evidence)?,
                at(consent.at),
            ],
        )?;
        Ok(())
    }

    fn same_mailbox(&self, person: &Id<Person>) -> Result<Vec<Id<Person>>, DbFault> {
        // Their emails go to one address each. Another one they have is no other mailbox to stop.
        self.0.rows(
            "SELECT person_id FROM people WHERE person_id = ?1
             UNION
             SELECT other.person_id FROM contact_points AS other
             WHERE other.kind = 'email' AND other.value = (
                 SELECT mine.value FROM contact_points AS mine
                 WHERE mine.person_id = ?1 AND mine.kind = 'email'
                 ORDER BY mine.is_primary DESC, mine.sign_in DESC LIMIT 1)",
            &[person.as_str().into()],
            |row| parsed(row, "person_id"),
        )
    }

    fn at_address(&self, address: &Email) -> Result<Vec<Id<Person>>, DbFault> {
        self.0.rows(
            "SELECT DISTINCT person_id FROM contact_points AS theirs
             WHERE kind = 'email' AND value = ?1 AND value = (
                 SELECT value FROM contact_points AS chosen
                 WHERE chosen.person_id = theirs.person_id AND chosen.kind = 'email'
                 ORDER BY is_primary DESC, sign_in DESC LIMIT 1)
             ORDER BY person_id",
            &[address.as_str().into()],
            |row| parsed(row, "person_id"),
        )
    }

    fn came_back(&self, address: &Email, since: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT OR IGNORE INTO returned_mail (address, since)
             SELECT ?1, ?2 WHERE EXISTS (
               SELECT 1 FROM contact_points WHERE kind = 'email' AND value = ?1)
             AND NOT EXISTS (
               SELECT 1 FROM contact_points
               WHERE kind = 'email' AND value = ?1 AND verified_at > ?2)",
            &[address.as_str().into(), at(since)],
        )?;
        Ok(())
    }

    fn arrived(&self, address: &Email) -> Result<(), DbFault> {
        self.0.run(
            "DELETE FROM returned_mail WHERE address = ?",
            &[address.as_str().into()],
        )?;
        Ok(())
    }

    fn comes_back(&self, person: &Id<Person>) -> Result<Option<Timestamp>, DbFault> {
        let found = self.0.rows(
            "SELECT since FROM returned_mail WHERE address = (
               SELECT value FROM contact_points WHERE person_id = ? AND kind = 'email'
               ORDER BY is_primary DESC, sign_in DESC LIMIT 1)",
            &[person.as_str().into()],
            |row| time(row, "since"),
        )?;
        Ok(first(found))
    }

    fn forget_returned(&self) -> Result<(), DbFault> {
        self.0.run(
            "DELETE FROM returned_mail WHERE address NOT IN (
               SELECT value FROM contact_points WHERE kind = 'email')",
            &[],
        )?;
        Ok(())
    }
}
