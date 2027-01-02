//! How people sign in, as staff see it, and whom they keep out.

use jiff::Timestamp;
use openmind_core::id::{Id, Person};
use openmind_core::outside::Provider;
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::accounts::{AccountCounts, AccountRepo, AccountRow, BlockRow};
use openmind_ports::repos::people::PersonName;

use super::SqlRepos;
use crate::columns::{at, chosen, first, maybe_parsed, number, parsed, time};

fn name(row: &dyn Row) -> Result<PersonName, DbFault> {
    Ok(PersonName {
        given: row.text("given_name")?,
        family: row.text("family_name")?,
    })
}

fn account(row: &dyn Row) -> Result<AccountRow, DbFault> {
    let seen_at = time(row, "seen_at")?;
    Ok(AccountRow {
        person: parsed(row, "person_id")?,
        name: name(row)?,
        email: maybe_parsed(row, "email")?,
        works_here: row.int("works_here")? == 1,
        last_seen_at: Some(seen_at).filter(|at| *at > Timestamp::UNIX_EPOCH),
        is_in: row.int("is_in")? == 1,
        is_blocked: row.int("is_blocked")? == 1,
    })
}

impl<S: Sql> AccountRepo for SqlRepos<'_, S> {
    fn block(&self, person: &Id<Person>) -> Result<Option<BlockRow>, DbFault> {
        let found = self.0.rows(
            "SELECT b.reason, b.blocked_at, coalesce(p.given_name, '') AS given_name,
               coalesce(p.family_name, '') AS family_name
             FROM sign_in_blocks AS b LEFT JOIN people AS p ON p.person_id = b.blocked_by
             WHERE b.person_id = ?",
            &[person.as_str().into()],
            |row| {
                Ok(BlockRow {
                    reason: row.text("reason")?,
                    by: name(row)?,
                    at: time(row, "blocked_at")?,
                })
            },
        )?;
        Ok(first(found))
    }

    fn set_block(
        &self,
        person: &Id<Person>,
        (reason, by): (&str, &Id<Person>),
        now: Timestamp,
    ) -> Result<(), DbFault> {
        self.0.run(
            "INSERT OR REPLACE INTO sign_in_blocks (person_id, reason, blocked_by, blocked_at)
             VALUES (?, ?, ?, ?)",
            &[
                person.as_str().into(),
                reason.into(),
                by.as_str().into(),
                at(now),
            ],
        )?;
        Ok(())
    }

    fn lift_block(&self, person: &Id<Person>) -> Result<u64, DbFault> {
        self.0.run(
            "DELETE FROM sign_in_blocks WHERE person_id = ?",
            &[person.as_str().into()],
        )
    }

    fn services_of(&self, person: &Id<Person>) -> Result<Vec<Provider>, DbFault> {
        self.0.rows(
            "SELECT DISTINCT provider FROM outside_identities WHERE person_id = ? ORDER BY provider",
            &[person.as_str().into()],
            |row| chosen(row, "provider"),
        )
    }

    fn last_seen(&self, person: &Id<Person>) -> Result<Option<Timestamp>, DbFault> {
        let found = self.0.rows(
            "SELECT max(at) AS seen_at FROM (
               SELECT last_seen_at AS at FROM auth_sessions WHERE person_id = ?1
               UNION ALL
               SELECT used_at FROM desk_turns WHERE person_id = ?1
               UNION ALL
               SELECT coalesce(renewed_at, created_at) FROM site_sessions WHERE person_id = ?1)
             HAVING seen_at IS NOT NULL",
            &[person.as_str().into()],
            |row| time(row, "seen_at"),
        )?;
        Ok(first(found))
    }

    fn recent(&self, most: u32, now: Timestamp) -> Result<Vec<AccountRow>, DbFault> {
        self.0.rows(
            "SELECT p.person_id, p.given_name, p.family_name,
               (SELECT value FROM contact_points WHERE person_id = p.person_id AND kind = 'email'
                  ORDER BY sign_in DESC, is_primary DESC LIMIT 1) AS email,
               EXISTS (SELECT 1 FROM role_grants
                  WHERE person_id = p.person_id AND revoked_at IS NULL) AS works_here,
               max(coalesce((SELECT max(last_seen_at) FROM auth_sessions
                  WHERE person_id = p.person_id), 0),
                 coalesce((SELECT max(used_at) FROM desk_turns
                  WHERE person_id = p.person_id), 0),
                 coalesce((SELECT max(coalesce(renewed_at, created_at)) FROM site_sessions
                  WHERE person_id = p.person_id), 0)) AS seen_at,
               (EXISTS (SELECT 1 FROM auth_sessions WHERE person_id = p.person_id
                    AND revoked_at IS NULL AND expires_at > ?1)
                  OR EXISTS (SELECT 1 FROM site_sessions WHERE person_id = p.person_id
                    AND revoked_at IS NULL AND expires_at > ?1)) AS is_in,
               EXISTS (SELECT 1 FROM sign_in_blocks WHERE person_id = p.person_id) AS is_blocked
             FROM (SELECT person_id FROM auth_sessions UNION SELECT person_id FROM site_sessions)
               JOIN people AS p USING (person_id)
             WHERE p.state = 'active'
             ORDER BY seen_at DESC, p.person_id LIMIT ?2",
            &[at(now), i64::from(most).into()],
            account,
        )
    }

    fn blocked(&self, most: u32, now: Timestamp) -> Result<Vec<AccountRow>, DbFault> {
        self.0.rows(
            "SELECT p.person_id, p.given_name, p.family_name,
               (SELECT value FROM contact_points WHERE person_id = p.person_id AND kind = 'email'
                  ORDER BY sign_in DESC, is_primary DESC LIMIT 1) AS email,
               EXISTS (SELECT 1 FROM role_grants
                  WHERE person_id = p.person_id AND revoked_at IS NULL) AS works_here,
               max(coalesce((SELECT max(last_seen_at) FROM auth_sessions
                  WHERE person_id = p.person_id), 0),
                 coalesce((SELECT max(used_at) FROM desk_turns
                  WHERE person_id = p.person_id), 0),
                 coalesce((SELECT max(coalesce(renewed_at, created_at)) FROM site_sessions
                  WHERE person_id = p.person_id), 0)) AS seen_at,
               (EXISTS (SELECT 1 FROM auth_sessions WHERE person_id = p.person_id
                    AND revoked_at IS NULL AND expires_at > ?1)
                  OR EXISTS (SELECT 1 FROM site_sessions WHERE person_id = p.person_id
                    AND revoked_at IS NULL AND expires_at > ?1)) AS is_in,
               EXISTS (SELECT 1 FROM sign_in_blocks WHERE person_id = p.person_id) AS is_blocked
             FROM sign_in_blocks AS b JOIN people AS p USING (person_id)
             WHERE p.state IN ('active', 'archived')
             ORDER BY b.blocked_at DESC, p.person_id LIMIT ?2",
            &[at(now), i64::from(most).into()],
            account,
        )
    }

    fn count_accounts(&self, now: Timestamp) -> Result<AccountCounts, DbFault> {
        let found = self.0.rows(
            "SELECT
               (SELECT count(DISTINCT person_id) FROM contact_points JOIN people USING (person_id)
                  WHERE sign_in = 1 AND state = 'active') AS accounts,
               (SELECT count(*) FROM (
                  SELECT person_id FROM auth_sessions WHERE revoked_at IS NULL AND expires_at > ?1
                  UNION
                  SELECT person_id FROM site_sessions WHERE revoked_at IS NULL AND expires_at > ?1)
                  JOIN people USING (person_id) WHERE state = 'active') AS signed_in,
               (SELECT count(*) FROM sign_in_blocks JOIN people USING (person_id)
                  WHERE state IN ('active', 'archived')) AS blocked",
            &[at(now)],
            |row| {
                Ok(AccountCounts {
                    accounts: number(row, "accounts")?,
                    signed_in: number(row, "signed_in")?,
                    blocked: number(row, "blocked")?,
                })
            },
        )?;
        Ok(first(found).unwrap_or_default())
    }
}
