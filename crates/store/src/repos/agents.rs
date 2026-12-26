//! Programs that act for people.

use jiff::Timestamp;
use openmind_core::agent::Program;
use openmind_core::id::{ApiGrant, Id, Person};
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::agents::{
    AccessToken, AgentRepo, AuthCode, GrantRow, NewGrant, ProgramKind,
};

use super::SqlRepos;
use crate::columns::{as_json, at, chosen, first, json, maybe_time, number, parsed, time, word};

const LIVE_GRANTS: &str = "
SELECT g.*, c.name AS program_name, c.kind, trim(p.given_name || ' ' || p.family_name) AS person_name
FROM api_grants g JOIN api_clients c USING (api_client_id) JOIN people p USING (person_id)
WHERE g.revoked_at IS NULL AND g.expires_at > ?1 AND p.state = 'active' AND c.archived_at IS NULL
  AND CASE WHEN ?2 IS NOT NULL THEN g.api_grant_id = ?2 ELSE g.refresh_number > 0 END
  AND (?3 IS NULL OR g.person_id = ?3)
ORDER BY g.granted_at DESC, g.api_grant_id DESC";
const PROGRAMS: &str = "
SELECT api_client_id, name, redirects_json FROM api_clients
WHERE kind = 'registered' AND archived_at IS NULL AND (?1 IS NULL OR api_client_id = ?1)
ORDER BY name COLLATE NOCASE";

fn read_program(row: &dyn Row) -> Result<Program, DbFault> {
    Ok(Program {
        id: row.text("api_client_id")?,
        name: row.text("name")?,
        returns: json(row, "redirects_json")?,
    })
}

fn read_grant(row: &dyn Row) -> Result<GrantRow, DbFault> {
    Ok(GrantRow {
        id: parsed(row, "api_grant_id")?,
        program: row.text("api_client_id")?,
        program_name: row.text("program_name")?,
        kind: chosen(row, "kind")?,
        person: parsed(row, "person_id")?,
        person_name: row.text("person_name")?,
        scopes: json(row, "scopes_json")?,
        refresh_number: number(row, "refresh_number")?,
        refreshed_at: maybe_time(row, "refreshed_at")?,
        granted_at: time(row, "granted_at")?,
        last_used_at: maybe_time(row, "last_used_at")?,
        expires_at: time(row, "expires_at")?,
    })
}

impl<S: Sql> AgentRepo for SqlRepos<'_, S> {
    fn program(&self, id: &str) -> Result<Option<Program>, DbFault> {
        let found = self.0.rows(PROGRAMS, &[id.into()], read_program)?;
        Ok(first(found))
    }

    fn programs(&self) -> Result<Vec<Program>, DbFault> {
        self.0.rows(PROGRAMS, &[None::<&str>.into()], read_program)
    }

    fn save_program(
        &self,
        program: &Program,
        kind: ProgramKind,
        by: &Id<Person>,
        now: Timestamp,
    ) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO api_clients
               (api_client_id, name, kind, redirects_json, created_by, created_at)
             VALUES (?, ?, ?, ?, ?, ?)
             ON CONFLICT DO UPDATE SET name = excluded.name, redirects_json = excluded.redirects_json",
            &[
                program.id.as_str().into(),
                program.name.as_str().into(),
                word(&kind)?,
                as_json(&program.returns)?,
                by.as_str().into(),
                at(now),
            ],
        )?;
        Ok(())
    }

    fn archive_program(&self, id: &str, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE api_clients SET archived_at = ? WHERE api_client_id = ?",
            &[at(now), id.into()],
        )?;
        self.0.run(
            "UPDATE api_grants SET revoked_at = ? WHERE api_client_id = ? AND revoked_at IS NULL",
            &[at(now), id.into()],
        )?;
        Ok(())
    }

    fn add_grant(&self, new: &NewGrant) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO api_grants (api_grant_id, api_client_id, person_id, scopes_json,
               refresh_number, granted_at, expires_at)
             VALUES (?, ?, ?, ?, 0, ?, ?)",
            &[
                new.id.as_str().into(),
                new.program.as_str().into(),
                new.person.as_str().into(),
                as_json(&new.scopes)?,
                at(new.at),
                at(new.expires_at),
            ],
        )?;
        Ok(())
    }

    fn grant(&self, id: &Id<ApiGrant>, now: Timestamp) -> Result<Option<GrantRow>, DbFault> {
        let one = [at(now), id.as_str().into(), None::<&str>.into()];
        Ok(first(self.0.rows(LIVE_GRANTS, &one, read_grant)?))
    }

    fn grants(&self, of: Option<&Id<Person>>, now: Timestamp) -> Result<Vec<GrantRow>, DbFault> {
        let all = [at(now), None::<&str>.into(), of.map(Id::as_str).into()];
        self.0.rows(LIVE_GRANTS, &all, read_grant)
    }

    fn end_grant(&self, id: &Id<ApiGrant>, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE api_grants SET revoked_at = ? WHERE api_grant_id = ? AND revoked_at IS NULL",
            &[at(now), id.as_str().into()],
        )?;
        Ok(())
    }

    fn end_grants(&self, of: Option<&Id<Person>>, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE api_grants SET revoked_at = ?1
             WHERE revoked_at IS NULL AND (?2 IS NULL OR person_id = ?2)",
            &[at(now), of.map(Id::as_str).into()],
        )?;
        Ok(())
    }

    fn set_refresh(&self, id: &Id<ApiGrant>, number: u32, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE api_grants SET refresh_number = ?, refreshed_at = ? WHERE api_grant_id = ?",
            &[i64::from(number).into(), at(now), id.as_str().into()],
        )?;
        Ok(())
    }

    fn used(&self, id: &Id<ApiGrant>, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE api_grants SET last_used_at = ? WHERE api_grant_id = ?",
            &[at(now), id.as_str().into()],
        )?;
        Ok(())
    }

    fn add_code(&self, hash: &str, code: &AuthCode) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO auth_codes (code_hash, api_grant_id, challenge, redirect, resource, expires_at)
             VALUES (?, ?, ?, ?, ?, ?)",
            &[
                hash.into(),
                code.grant.as_str().into(),
                code.challenge.as_str().into(),
                code.returns_to.as_str().into(),
                code.resource.as_str().into(),
                at(code.expires_at),
            ],
        )?;
        Ok(())
    }

    fn code(&self, hash: &str) -> Result<Option<AuthCode>, DbFault> {
        let found = self.0.rows(
            "SELECT * FROM auth_codes WHERE code_hash = ?",
            &[hash.into()],
            |row| {
                Ok(AuthCode {
                    grant: parsed(row, "api_grant_id")?,
                    challenge: row.text("challenge")?,
                    returns_to: row.text("redirect")?,
                    resource: row.text("resource")?,
                    expires_at: time(row, "expires_at")?,
                    used_at: maybe_time(row, "used_at")?,
                })
            },
        )?;
        Ok(first(found))
    }

    fn use_code(&self, hash: &str, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE auth_codes SET used_at = ? WHERE code_hash = ?",
            &[at(now), hash.into()],
        )?;
        Ok(())
    }

    fn add_token(&self, hash: &str, token: &AccessToken) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO api_tokens (token_hash, api_grant_id, resource, expires_at)
             VALUES (?, ?, ?, ?)",
            &[
                hash.into(),
                token.grant.as_str().into(),
                token.resource.as_str().into(),
                at(token.expires_at),
            ],
        )?;
        Ok(())
    }

    fn token(&self, hash: &str, now: Timestamp) -> Result<Option<AccessToken>, DbFault> {
        let found = self.0.rows(
            "SELECT * FROM api_tokens WHERE token_hash = ? AND expires_at > ?",
            &[hash.into(), at(now)],
            |row| {
                Ok(AccessToken {
                    grant: parsed(row, "api_grant_id")?,
                    resource: row.text("resource")?,
                    expires_at: time(row, "expires_at")?,
                })
            },
        )?;
        Ok(first(found))
    }

    fn forget(&self, ended_before: Timestamp) -> Result<(), DbFault> {
        for sql in [
            "DELETE FROM auth_codes WHERE expires_at < ?",
            "DELETE FROM api_tokens WHERE expires_at < ?",
        ] {
            self.0.run(sql, &[at(ended_before)])?;
        }
        Ok(())
    }
}
