//! Who is in the list of people that a connected newsletter tool has.

use openmind_core::consent::Consent;
use openmind_core::id::{Connection, Id};
use openmind_ports::database::{DbFault, Sql};
use openmind_ports::repos::linked::{AudienceLink, AudienceLinkRepo, AudienceRead, NewsPerson};

use super::SqlRepos;
use crate::columns::{
    as_json, chosen, first, json, maybe_at, maybe_parsed, maybe_time, parsed, time, word,
};

impl<S: Sql> AudienceLinkRepo for SqlRepos<'_, S> {
    fn news_people(&self) -> Result<Vec<NewsPerson>, DbFault> {
        self.0.rows(
            "SELECT p.person_id, p.given_name, p.family_name, p.locale, lower(c.value) AS address,
               said.state, said.evidence, said.at
             FROM consents AS said
             JOIN people AS p USING (person_id)
             JOIN contact_points AS c ON c.contact_point_id = (
               SELECT mine.contact_point_id FROM contact_points AS mine
               WHERE mine.person_id = p.person_id AND mine.kind = 'email'
               ORDER BY mine.is_primary DESC, mine.sign_in DESC LIMIT 1)
             WHERE said.channel = 'email' AND said.purpose = 'marketing' AND p.state = 'active'
             ORDER BY address, p.person_id",
            &[],
            |row| {
                Ok(NewsPerson {
                    person: parsed(row, "person_id")?,
                    address: row.text("address")?,
                    given_name: row.text("given_name")?,
                    family_name: row.text("family_name")?,
                    locale: maybe_parsed(row, "locale")?,
                    consent: Consent {
                        state: chosen(row, "state")?,
                        evidence: chosen(row, "evidence")?,
                        at: time(row, "at")?,
                    },
                })
            },
        )
    }

    fn in_audience(&self, id: &Id<Connection>) -> Result<Vec<AudienceLink>, DbFault> {
        self.0.rows(
            "SELECT address, state, content_hash, refused_at FROM audience_links
             WHERE connection_id = ? ORDER BY address",
            &[id.as_str().into()],
            |row| {
                Ok(AudienceLink {
                    address: row.text("address")?,
                    state: chosen(row, "state")?,
                    content_hash: row.text("content_hash")?,
                    refused_at: maybe_time(row, "refused_at")?,
                })
            },
        )
    }

    fn put_in_audience(&self, id: &Id<Connection>, link: &AudienceLink) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO audience_links (connection_id, address, state, content_hash, refused_at)
             VALUES (?, ?, ?, ?, ?)
             ON CONFLICT (connection_id, address) DO UPDATE SET
               state = excluded.state, content_hash = excluded.content_hash,
               refused_at = excluded.refused_at",
            &[
                id.as_str().into(),
                link.address.as_str().into(),
                word(&link.state)?,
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
