//! Who agreed to get marketing email.

use openmind_core::consent::Consent;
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
}
