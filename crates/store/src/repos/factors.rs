//! What people prove who they are with.

use jiff::Timestamp;
use openmind_core::id::{Id, Person};
use openmind_core::password::PasswordHash;
use openmind_ports::database::{DbFault, Sql};
use openmind_ports::repos::factors::{Authenticator, FactorRepo};

use super::SqlRepos;
use crate::columns::{at, first, maybe_time, number};

impl<S: Sql> FactorRepo for SqlRepos<'_, S> {
    fn password(&self, person: &Id<Person>) -> Result<Option<PasswordHash>, DbFault> {
        let found = self.0.rows(
            "SELECT hash FROM passwords WHERE person_id = ?",
            &[person.as_str().into()],
            |row| row.text("hash").map(PasswordHash::stored),
        )?;
        Ok(first(found))
    }

    fn set_password(
        &self,
        person: &Id<Person>,
        hash: &PasswordHash,
        now: Timestamp,
    ) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO passwords (person_id, hash, changed_at) VALUES (?, ?, ?)
             ON CONFLICT (person_id) DO UPDATE SET hash = excluded.hash,
               changed_at = excluded.changed_at",
            &[person.as_str().into(), hash.as_str().into(), at(now)],
        )?;
        Ok(())
    }

    fn authenticator(&self, person: &Id<Person>) -> Result<Option<Authenticator>, DbFault> {
        let found = self.0.rows(
            "SELECT secret_sealed, last_step, confirmed_at FROM authenticators WHERE person_id = ?",
            &[person.as_str().into()],
            |row| {
                Ok(Authenticator {
                    secret_sealed: row.text("secret_sealed")?,
                    last_step: row.int("last_step")?,
                    confirmed_at: maybe_time(row, "confirmed_at")?,
                })
            },
        )?;
        Ok(first(found))
    }

    fn start_authenticator(&self, person: &Id<Person>, sealed: &str) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO authenticators (person_id, secret_sealed, last_step) VALUES (?, ?, 0)
             ON CONFLICT (person_id) DO UPDATE SET secret_sealed = excluded.secret_sealed,
               last_step = 0 WHERE confirmed_at IS NULL",
            &[person.as_str().into(), sealed.into()],
        )?;
        Ok(())
    }

    fn use_authenticator(
        &self,
        person: &Id<Person>,
        step: i64,
        now: Timestamp,
    ) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE authenticators SET last_step = ?, confirmed_at = coalesce(confirmed_at, ?)
             WHERE person_id = ?",
            &[step.into(), at(now), person.as_str().into()],
        )?;
        Ok(())
    }

    fn remove_authenticator(&self, person: &Id<Person>) -> Result<(), DbFault> {
        self.0.run(
            "DELETE FROM authenticators WHERE person_id = ?",
            &[person.as_str().into()],
        )?;
        Ok(())
    }

    fn recovery_codes_left(&self, person: &Id<Person>) -> Result<u32, DbFault> {
        let found = self.0.rows(
            "SELECT count(*) AS n FROM recovery_codes WHERE person_id = ? AND used_at IS NULL",
            &[person.as_str().into()],
            |row| number(row, "n"),
        )?;
        Ok(first(found).unwrap_or_default())
    }

    fn set_recovery_codes(&self, person: &Id<Person>, hashes: &[String]) -> Result<(), DbFault> {
        self.0.run(
            "DELETE FROM recovery_codes WHERE person_id = ?",
            &[person.as_str().into()],
        )?;
        for hash in hashes {
            self.0.run(
                "INSERT INTO recovery_codes (person_id, code_hash) VALUES (?, ?)",
                &[person.as_str().into(), hash.as_str().into()],
            )?;
        }
        Ok(())
    }

    fn use_recovery_code(
        &self,
        person: &Id<Person>,
        hash: &str,
        now: Timestamp,
    ) -> Result<u64, DbFault> {
        self.0.run(
            "UPDATE recovery_codes SET used_at = ?
             WHERE person_id = ? AND code_hash = ? AND used_at IS NULL",
            &[at(now), person.as_str().into(), hash.into()],
        )
    }
}
