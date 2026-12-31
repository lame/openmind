//! What a website's own server gets for a person who signed in.

use jiff::Timestamp;
use openmind_core::id::{Id, SiteSession};
use openmind_core::sign_in::Used;
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::openid::{OpenIdCode, OpenIdCodeRow, OpenIdRepo};

use super::SqlRepos;
use crate::columns::{as_json, at, first, json, maybe_parsed, maybe_time, parsed, time};

fn code(row: &dyn Row) -> Result<OpenIdCode, DbFault> {
    Ok(OpenIdCode {
        code_hash: row.text("code_hash")?,
        site: parsed(row, "site_id")?,
        person: parsed(row, "person_id")?,
        callback: row.text("callback")?,
        scopes: json(row, "scopes_json")?,
        nonce: row.maybe_text("nonce")?,
        challenge: row.maybe_text("verifier_challenge")?,
        signed_in_at: time(row, "signed_in_at")?,
        expires_at: time(row, "expires_at")?,
    })
}

impl<S: Sql> OpenIdRepo for SqlRepos<'_, S> {
    fn add_openid_code(&self, new: &OpenIdCode, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO openid_codes (code_hash, site_id, person_id, callback, scopes_json,
               nonce, verifier_challenge, signed_in_at, created_at, expires_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                new.code_hash.as_str().into(),
                new.site.as_str().into(),
                new.person.as_str().into(),
                new.callback.as_str().into(),
                as_json(&new.scopes)?,
                new.nonce.as_deref().into(),
                new.challenge.as_deref().into(),
                at(new.signed_in_at),
                at(now),
                at(new.expires_at),
            ],
        )?;
        Ok(())
    }

    fn openid_code(&self, code_hash: &str) -> Result<Option<OpenIdCodeRow>, DbFault> {
        let found = self.0.rows(
            "SELECT * FROM openid_codes WHERE code_hash = ?",
            &[code_hash.into()],
            |row| {
                let used = maybe_time(row, "used_at")?;
                Ok(OpenIdCodeRow {
                    code: code(row)?,
                    used: used.map_or(Used::No, |_| Used::Yes),
                    session: maybe_parsed(row, "site_session_id")?,
                })
            },
        )?;
        Ok(first(found))
    }

    fn openid_code_of(&self, session: &Id<SiteSession>) -> Result<Option<OpenIdCode>, DbFault> {
        let found = self.0.rows(
            "SELECT * FROM openid_codes WHERE site_session_id = ?",
            &[session.as_str().into()],
            code,
        )?;
        Ok(first(found))
    }

    fn use_openid_code(
        &self,
        code_hash: &str,
        session: &Id<SiteSession>,
        now: Timestamp,
    ) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE openid_codes SET used_at = ?, site_session_id = ? WHERE code_hash = ?",
            &[at(now), session.as_str().into(), code_hash.into()],
        )?;
        Ok(())
    }

    fn forget_openid_codes(&self, ended_before: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "DELETE FROM openid_codes WHERE expires_at < ?1 AND NOT EXISTS (
               SELECT 1 FROM site_sessions AS s
               WHERE s.site_session_id = openid_codes.site_session_id
                 AND s.revoked_at IS NULL AND s.expires_at >= ?1)",
            &[at(ended_before)],
        )?;
        Ok(())
    }
}
