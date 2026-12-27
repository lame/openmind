//! Who is in the list of people that a connected newsletter tool has.

use openmind_core::consent::Consent;
use openmind_core::id::{Connection, Id};
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::linked::{AudienceLink, AudienceLinkRepo, AudienceRead, NewsPerson};

use super::SqlRepos;
use crate::columns::{
    as_json, chosen, first, json, maybe_at, maybe_parsed, maybe_time, parsed, word,
};

/// A person, the address that their emails go to, and what they said about news.
macro_rules! people {
    ($which:literal) => {
        concat!(
            "SELECT p.person_id, p.given_name, p.family_name, p.locale,
   lower(c.value) AS address, said.state, said.evidence, said.at
 FROM people AS p
 JOIN contact_points AS c ON c.contact_point_id = (
   SELECT mine.contact_point_id FROM contact_points AS mine
   WHERE mine.person_id = p.person_id AND mine.kind = 'email'
   ORDER BY mine.is_primary DESC, mine.sign_in DESC LIMIT 1)
 LEFT JOIN consents AS said ON said.person_id = p.person_id
   AND said.channel = 'email' AND said.purpose = 'marketing'
 WHERE p.state = 'active' AND ",
            $which,
            " ORDER BY address, p.person_id"
        )
    };
}

fn person(row: &dyn Row) -> Result<NewsPerson, DbFault> {
    let consent = match maybe_time(row, "at")? {
        Some(at) => Some(Consent {
            state: chosen(row, "state")?,
            evidence: chosen(row, "evidence")?,
            at,
        }),
        None => None,
    };
    Ok(NewsPerson {
        person: parsed(row, "person_id")?,
        address: row.text("address")?,
        given_name: row.text("given_name")?,
        family_name: row.text("family_name")?,
        locale: maybe_parsed(row, "locale")?,
        consent,
    })
}

fn link(row: &dyn Row) -> Result<AudienceLink, DbFault> {
    Ok(AudienceLink {
        address: row.text("address")?,
        state: chosen(row, "state")?,
        people: json(row, "people_json")?,
        said_at: maybe_time(row, "said_at")?,
        left_at: maybe_time(row, "left_at")?,
        content_hash: row.text("content_hash")?,
        refused_at: maybe_time(row, "refused_at")?,
    })
}

impl<S: Sql> AudienceLinkRepo for SqlRepos<'_, S> {
    fn news_people(&self) -> Result<Vec<NewsPerson>, DbFault> {
        self.0.rows(people!("said.at IS NOT NULL"), &[], person)
    }

    fn people_at(&self, addresses: &[String]) -> Result<Vec<NewsPerson>, DbFault> {
        self.0.rows(
            people!(
                "p.person_id IN (
                   SELECT person_id FROM contact_points
                   WHERE kind = 'email' AND value IN (SELECT value FROM json_each(?1)))
                 AND lower(c.value) IN (SELECT value FROM json_each(?1))"
            ),
            &[as_json(&addresses)?],
            person,
        )
    }

    fn in_audience(&self, id: &Id<Connection>) -> Result<Vec<AudienceLink>, DbFault> {
        self.0.rows(
            "SELECT * FROM audience_links WHERE connection_id = ? ORDER BY address",
            &[id.as_str().into()],
            link,
        )
    }

    fn audience_link(
        &self,
        id: &Id<Connection>,
        address: &str,
    ) -> Result<Option<AudienceLink>, DbFault> {
        let found = self.0.rows(
            "SELECT * FROM audience_links WHERE connection_id = ? AND address = ?",
            &[id.as_str().into(), address.into()],
            link,
        )?;
        Ok(first(found))
    }

    fn put_in_audience(&self, id: &Id<Connection>, link: &AudienceLink) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO audience_links (connection_id, address, state, people_json, said_at,
               left_at, content_hash, refused_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT (connection_id, address) DO UPDATE SET
               state = excluded.state, people_json = excluded.people_json,
               said_at = excluded.said_at, left_at = excluded.left_at,
               content_hash = excluded.content_hash, refused_at = excluded.refused_at",
            &[
                id.as_str().into(),
                link.address.as_str().into(),
                word(&link.state)?,
                as_json(&link.people)?,
                maybe_at(link.said_at),
                maybe_at(link.left_at),
                link.content_hash.as_str().into(),
                maybe_at(link.refused_at),
            ],
        )?;
        Ok(())
    }

    fn out_of_audience(&self, id: &Id<Connection>, address: &str) -> Result<(), DbFault> {
        self.0.run(
            "DELETE FROM audience_links WHERE connection_id = ? AND address = ?",
            &[id.as_str().into(), address.into()],
        )?;
        Ok(())
    }

    fn audience_read(&self, id: &Id<Connection>) -> Result<Option<AudienceRead>, DbFault> {
        let found = self.0.rows(
            "SELECT read_json FROM audience_reads WHERE connection_id = ?",
            &[id.as_str().into()],
            |row| json(row, "read_json"),
        )?;
        Ok(first(found))
    }

    fn keep_audience_read(&self, id: &Id<Connection>, read: &AudienceRead) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO audience_reads (connection_id, read_json) VALUES (?, ?)
             ON CONFLICT (connection_id) DO UPDATE SET read_json = excluded.read_json",
            &[id.as_str().into(), as_json(read)?],
        )?;
        Ok(())
    }

    fn forget_audience(&self, id: &Id<Connection>) -> Result<(), DbFault> {
        for sql in [
            "DELETE FROM audience_links WHERE connection_id = ?",
            "DELETE FROM audience_reads WHERE connection_id = ?",
        ] {
            self.0.run(sql, &[id.as_str().into()])?;
        }
        Ok(())
    }
}
