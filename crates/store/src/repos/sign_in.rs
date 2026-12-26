//! Codes on their way, and sessions.

use jiff::Timestamp;
use openmind_core::id::{AuthSession, Challenge, Id, Person};
use openmind_core::sign_in::{ChallengeFacts, Used};
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::sign_in::{
    ChallengeKind, ChallengeRow, NewChallenge, NewSession, SessionRow, SignInRepo,
};
use serde::{Deserialize, Serialize};

use super::SqlRepos;
use crate::columns::{at, chosen, first, json, maybe_at, maybe_time, number, parsed, time, word};

/// `data_json`.
#[derive(Serialize, Deserialize)]
struct ChallengeData {
    v: u8,
    sealed: Option<String>,
    language: Option<String>,
}

fn challenge(row: &dyn Row) -> Result<ChallengeRow, DbFault> {
    let data: ChallengeData = json(row, "data_json")?;
    let used = maybe_time(row, "used_at")?;
    Ok(ChallengeRow {
        id: parsed(row, "challenge_id")?,
        sealed: data.sealed,
        language: data.language,
        facts: ChallengeFacts {
            tries_left: number(row, "attempts_left")?,
            expires_at: time(row, "expires_at")?,
            used: used.map_or(Used::No, |_| Used::Yes),
        },
    })
}

fn session(row: &dyn Row) -> Result<SessionRow, DbFault> {
    Ok(SessionRow {
        id: parsed(row, "auth_session_id")?,
        person: parsed(row, "person_id")?,
        client: chosen(row, "client")?,
        proof: chosen(row, "strength")?,
        strong_until: maybe_time(row, "strong_until")?,
        created_at: time(row, "created_at")?,
        last_seen_at: time(row, "last_seen_at")?,
    })
}

impl<S: Sql> SignInRepo for SqlRepos<'_, S> {
    fn add_challenge(&self, new: &NewChallenge) -> Result<(), DbFault> {
        let data = ChallengeData {
            v: 1,
            sealed: new.sealed.clone(),
            language: new.language.clone(),
        };
        let data = serde_json::to_string(&data).map_err(|_| DbFault::TooLarge)?;
        self.0.run(
            "INSERT INTO auth_challenges
             (challenge_id, kind, subject_hash, data_json, attempts_left, expires_at)
             VALUES (?, ?, ?, ?, ?, ?)",
            &[
                new.id.as_str().into(),
                word(&new.kind)?,
                new.subject_hash.as_str().into(),
                data.as_str().into(),
                i64::from(new.tries_left).into(),
                at(new.expires_at),
            ],
        )?;
        Ok(())
    }

    fn challenge(
        &self,
        kind: ChallengeKind,
        id: &Id<Challenge>,
    ) -> Result<Option<ChallengeRow>, DbFault> {
        let found = self.0.rows(
            "SELECT challenge_id, data_json, attempts_left, expires_at, used_at
             FROM auth_challenges WHERE challenge_id = ? AND kind = ?",
            &[id.as_str().into(), word(&kind)?],
            challenge,
        )?;
        Ok(first(found))
    }

    fn challenge_about(
        &self,
        kind: ChallengeKind,
        subject_hash: &str,
    ) -> Result<Option<ChallengeRow>, DbFault> {
        let found = self.0.rows(
            "SELECT challenge_id, data_json, attempts_left, expires_at, used_at
             FROM auth_challenges WHERE subject_hash = ? AND kind = ?
             ORDER BY challenge_id DESC LIMIT 1",
            &[subject_hash.into(), word(&kind)?],
            challenge,
        )?;
        Ok(first(found))
    }

    fn count_challenges(
        &self,
        kind: ChallengeKind,
        subject_hash: &str,
        ending_after: Timestamp,
    ) -> Result<u32, DbFault> {
        let found = self.0.rows(
            "SELECT count(*) AS n FROM auth_challenges
             WHERE subject_hash = ? AND kind = ? AND expires_at > ?",
            &[subject_hash.into(), word(&kind)?, at(ending_after)],
            |row| number(row, "n"),
        )?;
        Ok(first(found).unwrap_or_default())
    }

    fn spend_try(&self, id: &Id<Challenge>) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE auth_challenges SET attempts_left = attempts_left - 1
             WHERE challenge_id = ? AND attempts_left > 0",
            &[id.as_str().into()],
        )?;
        Ok(())
    }

    fn use_up(&self, id: &Id<Challenge>, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE auth_challenges SET used_at = ? WHERE challenge_id = ?",
            &[at(now), id.as_str().into()],
        )?;
        Ok(())
    }

    fn forget_challenges(&self, ended_before: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "DELETE FROM auth_challenges WHERE expires_at < ?",
            &[at(ended_before)],
        )?;
        Ok(())
    }

    fn add_session(&self, new: &NewSession, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO auth_sessions
             (auth_session_id, person_id, token_hash, client, strength, created_at, strong_until,
              last_seen_at, expires_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                new.id.as_str().into(),
                new.person.as_str().into(),
                new.token_hash.as_str().into(),
                word(&new.client)?,
                word(&new.proof)?,
                at(now),
                maybe_at(new.strong_until),
                at(now),
                at(new.expires_at),
            ],
        )?;
        Ok(())
    }

    fn session(&self, token_hash: &str, now: Timestamp) -> Result<Option<SessionRow>, DbFault> {
        let found = self.0.rows(
            "SELECT auth_session_id, person_id, client, strength, strong_until,
               auth_sessions.created_at, last_seen_at
             FROM auth_sessions JOIN people USING (person_id)
             WHERE token_hash = ? AND revoked_at IS NULL AND expires_at > ? AND state = 'active'",
            &[token_hash.into(), at(now)],
            session,
        )?;
        Ok(first(found))
    }

    fn sessions_of(&self, person: &Id<Person>, now: Timestamp) -> Result<Vec<SessionRow>, DbFault> {
        self.0.rows(
            "SELECT auth_session_id, person_id, client, strength, strong_until, created_at,
               last_seen_at
             FROM auth_sessions
             WHERE person_id = ? AND revoked_at IS NULL AND expires_at > ?
             ORDER BY last_seen_at DESC LIMIT 100",
            &[person.as_str().into(), at(now)],
            session,
        )
    }

    fn seen(
        &self,
        id: &Id<AuthSession>,
        now: Timestamp,
        expires_at: Timestamp,
    ) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE auth_sessions SET last_seen_at = ?, expires_at = ? WHERE auth_session_id = ?",
            &[at(now), at(expires_at), id.as_str().into()],
        )?;
        Ok(())
    }

    fn end_session(
        &self,
        person: &Id<Person>,
        id: &Id<AuthSession>,
        now: Timestamp,
    ) -> Result<u64, DbFault> {
        self.0.run(
            "UPDATE auth_sessions SET revoked_at = ?
             WHERE auth_session_id = ? AND person_id = ? AND revoked_at IS NULL",
            &[at(now), id.as_str().into(), person.as_str().into()],
        )
    }
}
