//! Who is signed in on the studio's websites, and the codes on their way there.

use jiff::Timestamp;
use openmind_core::id::{Challenge, Id, Person, Site, SiteSession};
use openmind_core::sign_in::{ChallengeFacts, CodesSent, Used};
use openmind_core::site::Origin;
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::sign_in::CodeAsked;
use openmind_ports::repos::site_sessions::{
    NewSiteCode, NewSiteGrant, SiteCodeRow, SiteGrantRow, SitePlace, SiteSessionRepo,
    SiteSessionRow,
};

use super::SqlRepos;
use super::sign_in::counted;
use crate::columns::{as_json, at, chosen, first, maybe_at, maybe_time, number, parsed, time};

/// It was read when the website was written down, and is taken as it is.
fn origin(row: &dyn Row) -> Result<Origin, DbFault> {
    chosen(row, "origin")
}

pub fn place(row: &dyn Row) -> Result<SitePlace, DbFault> {
    Ok(SitePlace {
        site: parsed(row, "site_id")?,
        origin: origin(row)?,
    })
}

pub fn facts(row: &dyn Row) -> Result<ChallengeFacts, DbFault> {
    let used = maybe_time(row, "used_at")?;
    Ok(ChallengeFacts {
        tries_left: number(row, "attempts_left")?,
        expires_at: time(row, "expires_at")?,
        used: used.map_or(Used::No, |_| Used::Yes),
    })
}

fn code(row: &dyn Row) -> Result<SiteCodeRow, DbFault> {
    Ok(SiteCodeRow {
        place: place(row)?,
        address_sealed: row.text("address_sealed")?,
        language: row.maybe_text("language")?,
        facts: facts(row)?,
    })
}

fn grant(row: &dyn Row) -> Result<SiteGrantRow, DbFault> {
    Ok(SiteGrantRow {
        id: parsed(row, "challenge_id")?,
        place: place(row)?,
        person: parsed(row, "person_id")?,
        challenge: row.text("verifier_challenge")?,
        facts: facts(row)?,
    })
}

fn session(row: &dyn Row) -> Result<SiteSessionRow, DbFault> {
    let renewal = row.maybe_int("renewal_number")?;
    let renewal = renewal.map(u32::try_from).transpose();
    Ok(SiteSessionRow {
        id: parsed(row, "site_session_id")?,
        site: parsed(row, "site_id")?,
        person: parsed(row, "person_id")?,
        origin: origin(row)?,
        renewal: renewal.map_err(|_| DbFault::Corrupt {
            column: "renewal_number",
        })?,
        renewed_at: maybe_time(row, "renewed_at")?,
        created_at: time(row, "created_at")?,
        expires_at: time(row, "expires_at")?,
    })
}

impl<S: Sql> SiteSessionRepo for SqlRepos<'_, S> {
    fn add_code(&self, new: &NewSiteCode, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO site_challenges (challenge_id, site_id, origin, kind, subject_hash,
               from_hash, address_sealed, language, created_at, attempts_left, expires_at)
             VALUES (?, ?, ?, 'email_code', ?, ?, ?, ?, ?, ?, ?)",
            &[
                new.id.as_str().into(),
                new.place.site.as_str().into(),
                new.place.origin.as_str().into(),
                new.subject_hash.as_str().into(),
                new.from_hash.as_str().into(),
                new.address_sealed.as_str().into(),
                new.language.as_str().into(),
                at(now),
                i64::from(new.tries_left).into(),
                at(new.expires_at),
            ],
        )?;
        Ok(())
    }

    fn code(&self, id: &Id<Challenge>) -> Result<Option<SiteCodeRow>, DbFault> {
        let found = self.0.rows(
            "SELECT * FROM site_challenges WHERE challenge_id = ? AND kind = 'email_code'",
            &[id.as_str().into()],
            code,
        )?;
        Ok(first(found))
    }

    fn site_codes_sent(
        &self,
        asked: CodeAsked<'_>,
        since: Timestamp,
    ) -> Result<CodesSent, DbFault> {
        let found = self.0.rows(
            "SELECT count(*) AS in_all, count(CASE WHEN from_hash = ? THEN 1 END) AS from_here
             FROM site_challenges WHERE kind = 'email_code' AND subject_hash = ? AND created_at > ?",
            &[asked.from.into(), asked.subject.into(), at(since)],
            counted,
        )?;
        first(found).ok_or(DbFault::Corrupt { column: "in_all" })
    }

    fn add_grant(&self, new: &NewSiteGrant, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO site_challenges (challenge_id, site_id, origin, kind, subject_hash,
               person_id, created_at, verifier_challenge, attempts_left, expires_at)
             VALUES (?, ?, ?, 'grant', ?, ?, ?, ?, 1, ?)",
            &[
                new.id.as_str().into(),
                new.place.site.as_str().into(),
                new.place.origin.as_str().into(),
                new.code_hash.as_str().into(),
                new.person.as_str().into(),
                at(now),
                new.challenge.as_str().into(),
                at(new.expires_at),
            ],
        )?;
        Ok(())
    }

    fn grant(&self, code_hash: &str) -> Result<Option<SiteGrantRow>, DbFault> {
        let found = self.0.rows(
            "SELECT * FROM site_challenges WHERE subject_hash = ? AND kind = 'grant'",
            &[code_hash.into()],
            grant,
        )?;
        Ok(first(found))
    }

    fn spend_site_try(&self, id: &Id<Challenge>) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE site_challenges SET attempts_left = attempts_left - 1
             WHERE challenge_id = ? AND attempts_left > 0",
            &[id.as_str().into()],
        )?;
        Ok(())
    }

    fn use_up_site(&self, id: &Id<Challenge>, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE site_challenges SET used_at = ? WHERE challenge_id = ?",
            &[at(now), id.as_str().into()],
        )?;
        Ok(())
    }

    fn forget_codes(&self, ended_before: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "DELETE FROM site_challenges WHERE expires_at < ? AND kind <> 'saved_card'",
            &[at(ended_before)],
        )?;
        Ok(())
    }

    fn add_site_session(&self, new: &SiteSessionRow) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO site_sessions (site_session_id, site_id, person_id, origin,
               renewal_number, renewed_at, created_at, expires_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                new.id.as_str().into(),
                new.site.as_str().into(),
                new.person.as_str().into(),
                new.origin.as_str().into(),
                new.renewal.map(i64::from).into(),
                maybe_at(new.renewed_at),
                at(new.created_at),
                at(new.expires_at),
            ],
        )?;
        Ok(())
    }

    fn site_session(
        &self,
        id: &Id<SiteSession>,
        now: Timestamp,
    ) -> Result<Option<SiteSessionRow>, DbFault> {
        let found = self.0.rows(
            "SELECT s.* FROM site_sessions AS s JOIN people AS p USING (person_id)
             WHERE s.site_session_id = ? AND s.revoked_at IS NULL AND s.expires_at > ?
               AND p.state = 'active'",
            &[id.as_str().into(), at(now)],
            session,
        )?;
        Ok(first(found))
    }

    fn site_sessions_of(
        &self,
        person: &Id<Person>,
        now: Timestamp,
    ) -> Result<Vec<SiteSessionRow>, DbFault> {
        self.0.rows(
            "SELECT * FROM site_sessions
             WHERE person_id = ? AND revoked_at IS NULL AND expires_at > ?
             ORDER BY site_session_id DESC",
            &[person.as_str().into(), at(now)],
            session,
        )
    }

    fn renew(
        &self,
        id: &Id<SiteSession>,
        number: u32,
        (now, expires_at): (Timestamp, Timestamp),
    ) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE site_sessions SET renewal_number = ?, renewed_at = ?, expires_at = ?
             WHERE site_session_id = ?",
            &[
                i64::from(number).into(),
                at(now),
                at(expires_at),
                id.as_str().into(),
            ],
        )?;
        Ok(())
    }

    fn end_site_session(&self, id: &Id<SiteSession>, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE site_sessions SET revoked_at = ?
             WHERE site_session_id = ? AND revoked_at IS NULL",
            &[at(now), id.as_str().into()],
        )?;
        Ok(())
    }

    fn end_site_sessions_of(&self, person: &Id<Person>, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE site_sessions SET revoked_at = ? WHERE person_id = ? AND revoked_at IS NULL",
            &[at(now), person.as_str().into()],
        )?;
        self.0.run(
            "UPDATE site_challenges SET used_at = ?
             WHERE person_id = ? AND kind = 'grant' AND used_at IS NULL",
            &[at(now), person.as_str().into()],
        )?;
        self.0.run(
            "UPDATE openid_codes SET used_at = ? WHERE person_id = ? AND used_at IS NULL",
            &[at(now), person.as_str().into()],
        )?;
        Ok(())
    }

    fn end_elsewhere(
        &self,
        site: &Id<Site>,
        origins: &[Origin],
        now: Timestamp,
    ) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE site_sessions SET revoked_at = ?
             WHERE site_id = ? AND revoked_at IS NULL
               AND origin NOT IN (SELECT value FROM json_each(?))",
            &[at(now), site.as_str().into(), as_json(origins)?],
        )?;
        Ok(())
    }
}
