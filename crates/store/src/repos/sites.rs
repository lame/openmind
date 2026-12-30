//! The studio's own websites.

use jiff::Timestamp;
use openmind_core::id::{Id, Order, Site, SiteKey};
use openmind_core::site_key::KeyFacts;
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::Saved;
use openmind_ports::repos::sites::{OrderFrom, SiteBuildRow, SiteKeyRow, SiteRepo, SiteRow};

use super::SqlRepos;
use crate::columns::{
    as_json, at, first, json, maybe_at, maybe_parsed, maybe_time, number, parsed, saved, time,
};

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
    fn builds(&self) -> Result<Vec<SiteBuildRow>, DbFault> {
        self.0.rows(
            "SELECT b.* FROM site_rebuilds AS b JOIN sites AS s USING (site_id)
             WHERE s.removed_at IS NULL ORDER BY b.site_id",
            &[],
            |row| {
                let went_well = row.maybe_int("went_well")?;
                Ok(SiteBuildRow {
                    site: parsed(row, "site_id")?,
                    host: row.text("host")?,
                    address_sealed: row.text("hook_sealed")?,
                    seen: row.maybe_text("seen")?,
                    asked_at: maybe_time(row, "asked_at")?,
                    went_well: went_well.map(|well| well != 0),
                })
            },
        )
    }

    fn keep_build(&self, build: &SiteBuildRow) -> Result<(), DbFault> {
        self.0.run(
            "INSERT OR REPLACE INTO site_rebuilds
               (site_id, hook_sealed, host, seen, asked_at, went_well)
             VALUES (?, ?, ?, ?, ?, ?)",
            &[
                build.site.as_str().into(),
                build.address_sealed.as_str().into(),
                build.host.as_str().into(),
                build.seen.as_deref().into(),
                maybe_at(build.asked_at),
                build.went_well.map(i64::from).into(),
            ],
        )?;
        Ok(())
    }

    fn stop_build(&self, site: &Id<Site>) -> Result<(), DbFault> {
        self.0.run(
            "DELETE FROM site_rebuilds WHERE site_id = ?",
            &[site.as_str().into()],
        )?;
        Ok(())
    }

    fn site_keys(&self, since: Timestamp) -> Result<Vec<SiteKeyRow>, DbFault> {
        self.0.rows(
            "SELECT k.* FROM site_keys AS k JOIN sites AS s USING (site_id)
             WHERE k.ended_at IS NULL AND k.expires_at > ? AND s.removed_at IS NULL
             ORDER BY k.site_key_id",
            &[at(since)],
            |row| {
                Ok(SiteKeyRow {
                    facts: KeyFacts {
                        id: parsed(row, "site_key_id")?,
                        site: parsed(row, "site_id")?,
                        ends_at: time(row, "expires_at")?,
                    },
                    name: row.text("name")?,
                })
            },
        )
    }

    fn add_site_key(&self, key: &SiteKeyRow, when: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO site_keys (site_key_id, site_id, name, created_at, expires_at)
             VALUES (?, ?, ?, ?, ?)",
            &[
                key.facts.id.as_str().into(),
                key.facts.site.as_str().into(),
                key.name.as_str().into(),
                at(when),
                at(key.facts.ends_at),
            ],
        )?;
        Ok(())
    }

    fn end_site_key(&self, key: &Id<SiteKey>, when: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE site_keys SET ended_at = ? WHERE site_key_id = ? AND ended_at IS NULL",
            &[at(when), key.as_str().into()],
        )?;
        Ok(())
    }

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

    fn note_order(&self, order: &Id<Order>, from: &OrderFrom) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO site_orders (order_id, site_id, origin, site_data_json)
             VALUES (?, ?, ?, ?)",
            &[
                order.as_str().into(),
                from.site.as_str().into(),
                from.origin.as_str().into(),
                as_json(&from.data)?,
            ],
        )?;
        Ok(())
    }

    fn order_from(&self, order: &Id<Order>) -> Result<Option<OrderFrom>, DbFault> {
        let found = self.0.rows(
            "SELECT site_id, origin, site_data_json FROM site_orders WHERE order_id = ?",
            &[order.as_str().into()],
            |row| {
                Ok(OrderFrom {
                    site: parsed(row, "site_id")?,
                    origin: row.text("origin")?,
                    data: json(row, "site_data_json")?,
                })
            },
        )?;
        Ok(first(found))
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
