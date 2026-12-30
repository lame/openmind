//! The services people may sign in with, and who they are there.

use jiff::Timestamp;
use openmind_core::id::{Id, Person};
use openmind_core::outside::Provider;
use openmind_ports::database::{DbFault, Sql};
use openmind_ports::repos::outside::{OutsideRepo, ProviderRow};

use super::SqlRepos;
use crate::columns::{at, chosen, first, parsed, word};

impl<S: Sql> OutsideRepo for SqlRepos<'_, S> {
    fn providers(&self) -> Result<Vec<ProviderRow>, DbFault> {
        self.0.rows(
            "SELECT provider, client_id, secret_sealed FROM sign_in_providers ORDER BY provider",
            &[],
            |row| {
                Ok(ProviderRow {
                    provider: chosen(row, "provider")?,
                    client_id: row.text("client_id")?,
                    secret_sealed: row.text("secret_sealed")?,
                })
            },
        )
    }

    fn set_provider(&self, row: &ProviderRow, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO sign_in_providers (provider, client_id, secret_sealed, changed_at)
             VALUES (?, ?, ?, ?)
             ON CONFLICT (provider) DO UPDATE SET client_id = excluded.client_id,
               secret_sealed = excluded.secret_sealed, changed_at = excluded.changed_at",
            &[
                word(&row.provider)?,
                row.client_id.as_str().into(),
                row.secret_sealed.as_str().into(),
                at(now),
            ],
        )?;
        Ok(())
    }

    fn remove_provider(&self, provider: Provider) -> Result<u64, DbFault> {
        self.0.run(
            "DELETE FROM sign_in_providers WHERE provider = ?",
            &[word(&provider)?],
        )
    }

    fn person(&self, provider: Provider, subject: &str) -> Result<Option<Id<Person>>, DbFault> {
        let found = self.0.rows(
            "SELECT person_id FROM outside_identities JOIN people USING (person_id)
             WHERE provider = ? AND subject = ? AND state = 'active'",
            &[word(&provider)?, subject.into()],
            |row| parsed(row, "person_id"),
        )?;
        Ok(first(found))
    }

    fn add_identity(
        &self,
        person: &Id<Person>,
        provider: Provider,
        subject: &str,
        now: Timestamp,
    ) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO outside_identities (provider, subject, person_id, added_at)
             VALUES (?, ?, ?, ?)
             ON CONFLICT (provider, subject) DO UPDATE SET person_id = excluded.person_id,
               added_at = excluded.added_at",
            &[
                word(&provider)?,
                subject.into(),
                person.as_str().into(),
                at(now),
            ],
        )?;
        Ok(())
    }

    fn remove_identities(&self, person: &Id<Person>, provider: Provider) -> Result<u64, DbFault> {
        self.0.run(
            "DELETE FROM outside_identities WHERE person_id = ? AND provider = ?",
            &[person.as_str().into(), word(&provider)?],
        )
    }
}
