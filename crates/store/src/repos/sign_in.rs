//! Codes on their way, and sessions.

use jiff::Timestamp;
use openmind_core::id::{AuthSession, Challenge, Id, Person};
use openmind_core::sign_in::{ChallengeFacts, CodesSent, Proof, TRIES, Used};
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::sign_in::{
    ChallengeKind, ChallengeRow, CodeAsked, NewChallenge, NewSession, SessionRow, SignInRepo,
};

use super::SqlRepos;
use crate::columns::{at, chosen, first, json, maybe_at, maybe_time, number, parsed, time, word};

fn challenge(row: &dyn Row) -> Result<ChallengeRow, DbFault> {
    let used = maybe_time(row, "used_at")?;
    Ok(ChallengeRow {
        id: parsed(row, "challenge_id")?,
        data: json(row, "data_json")?,
        facts: ChallengeFacts {
            tries_left: number(row, "attempts_left")?,
            expires_at: time(row, "expires_at")?,
            used: used.map_or(Used::No, |_| Used::Yes),
        },
    })
}

/// Also read from the codes for websites.
pub(super) fn counted(row: &dyn Row) -> Result<CodesSent, DbFault> {
    Ok(CodesSent {
        from_here: number(row, "from_here")?,
        in_all: number(row, "in_all")?,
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
        let data = serde_json::to_string(&new.data).map_err(|_| DbFault::TooLarge)?;
        self.0.run(
            "INSERT INTO auth_challenges
             (challenge_id, kind, subject_hash, from_hash, data_json, attempts_left, expires_at)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
            &[
                new.id.as_str().into(),
                word(&new.kind)?,
                new.subject_hash.as_str().into(),
                new.from_hash.as_deref().into(),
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

    fn codes_sent(
        &self,
        kind: ChallengeKind,
        asked: CodeAsked<'_>,
        ending_after: Timestamp,
    ) -> Result<CodesSent, DbFault> {
        let found = self.0.rows(
            "SELECT count(*) AS in_all, count(CASE WHEN from_hash = ? THEN 1 END) AS from_here
             FROM auth_challenges WHERE subject_hash = ? AND kind = ? AND expires_at > ?",
            &[
                asked.from.into(),
                asked.subject.into(),
                word(&kind)?,
                at(ending_after),
            ],
            counted,
        )?;
        first(found).ok_or(DbFault::Corrupt { column: "in_all" })
    }

    fn count_failed(
        &self,
        kind: ChallengeKind,
        subject_hash: &str,
        ending_after: Timestamp,
    ) -> Result<u32, DbFault> {
        let found = self.0.rows(
            "SELECT count(*) AS n FROM auth_challenges
             WHERE subject_hash = ? AND kind = ? AND expires_at > ? AND used_at IS NULL
               AND attempts_left < ?",
            &[
                subject_hash.into(),
                word(&kind)?,
                at(ending_after),
                i64::from(TRIES).into(),
            ],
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
        let mut all = self.0.rows(
            "SELECT auth_session_id, person_id, client, strength, strong_until, created_at,
               last_seen_at
             FROM auth_sessions
             WHERE person_id = ? AND revoked_at IS NULL AND expires_at > ?
             ORDER BY last_seen_at DESC LIMIT 100",
            &[person.as_str().into(), at(now)],
            session,
        )?;
        all.extend(self.turns_of(person, now)?);
        Ok(all)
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

    fn strengthen(
        &self,
        id: &Id<AuthSession>,
        proof: Proof,
        strong_until: Timestamp,
    ) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE auth_sessions SET strength = ?, strong_until = ? WHERE auth_session_id = ?",
            &[word(&proof)?, at(strong_until), id.as_str().into()],
        )?;
        self.strengthen_turn(id, proof, strong_until)
    }

    fn end_other_sessions(
        &self,
        person: &Id<Person>,
        keep: Option<&Id<AuthSession>>,
        now: Timestamp,
    ) -> Result<Vec<Id<AuthSession>>, DbFault> {
        let mut ended = self.0.rows(
            "UPDATE auth_sessions SET revoked_at = ?
             WHERE person_id = ? AND revoked_at IS NULL AND auth_session_id IS NOT ?
               AND expires_at > ?
             RETURNING auth_session_id",
            &[
                at(now),
                person.as_str().into(),
                keep.map(Id::as_str).into(),
                at(now),
            ],
            |row| parsed(row, "auth_session_id"),
        )?;
        ended.extend(self.end_other_turns(person, keep, now)?);
        Ok(ended)
    }

    fn end_session(
        &self,
        person: &Id<Person>,
        id: &Id<AuthSession>,
        now: Timestamp,
    ) -> Result<u64, DbFault> {
        let ended = self.0.run(
            "UPDATE auth_sessions SET revoked_at = ?
             WHERE auth_session_id = ? AND person_id = ? AND revoked_at IS NULL",
            &[at(now), id.as_str().into(), person.as_str().into()],
        )?;
        Ok(ended.saturating_add(self.end_turn(person, id, now)?))
    }
}
