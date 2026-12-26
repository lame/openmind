//! The studio's own websites.

use jiff::Timestamp;
use openmind_core::id::{Id, Site};
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::Saved;
use openmind_ports::repos::sites::{SiteRepo, SiteRow};

use super::SqlRepos;
use crate::columns::{as_json, at, json, maybe_parsed, number, parsed, saved};

fn site(row: &dyn Row) -> Result<SiteRow, DbFault> {
    Ok(SiteRow {
        id: parsed(row, "site_id")?,
        studio: maybe_parsed(row, "studio_id")?,
        name: row.text("name")?,
        origins: json(row, "origins_json")?,
        returns: json(row, "returns_json")?,
        allows: json(row, "allows_json")?,
        version: number(row, "version")?,
    })
}

impl<S: Sql> SiteRepo for SqlRepos<'_, S> {
    fn list(&self) -> Result<Vec<SiteRow>, DbFault> {
        self.0.rows(
            "SELECT * FROM sites WHERE removed_at IS NULL ORDER BY site_id",
            &[],
            site,
        )
    }

    fn add(&self, site: &SiteRow, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO sites (site_id, studio_id, name, origins_json, returns_json, allows_json,
               created_at, version)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                site.id.as_str().into(),
                site.studio.as_ref().map(Id::as_str).into(),
                site.name.as_str().into(),
                as_json(&site.origins)?,
                as_json(&site.returns)?,
                as_json(&site.allows)?,
                at(now),
                i64::from(site.version).into(),
            ],
        )?;
        Ok(())
    }

    fn change(&self, site: &SiteRow) -> Result<Saved, DbFault> {
        let changed = self.0.run(
            "UPDATE sites
             SET name = ?, origins_json = ?, returns_json = ?, allows_json = ?, version = version + 1
             WHERE site_id = ? AND version = ? AND removed_at IS NULL",
            &[
                site.name.as_str().into(),
                as_json(&site.origins)?,
                as_json(&site.returns)?,
                as_json(&site.allows)?,
                site.id.as_str().into(),
                i64::from(site.version).into(),
            ],
        )?;
        Ok(saved(changed))
    }

    fn remove(&self, site: &Id<Site>, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE sites SET removed_at = ?, origins_json = '[]', returns_json = '[]'
             WHERE site_id = ? AND removed_at IS NULL",
            &[at(now), site.as_str().into()],
        )?;
        Ok(())
    }
}
