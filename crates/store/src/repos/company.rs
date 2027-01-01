//! The company, its merchants and studios.

use jiff::Timestamp;
use openmind_core::id::{Id, Studio};
use openmind_core::locale::Locale;
use openmind_core::zone::Zone;
use openmind_ports::database::{DbFault, Sql};
use openmind_ports::repos::{Company, CompanyRepo, NewCompany, Saved};

use super::SqlRepos;
use crate::columns::{first, json, number, parsed, word};

impl<S: Sql> CompanyRepo for SqlRepos<'_, S> {
    fn id(&self) -> Result<String, DbFault> {
        let found = self.0.rows("SELECT company_id FROM company", &[], |row| {
            row.text("company_id")
        })?;
        first(found).ok_or(DbFault::Corrupt {
            column: "company_id",
        })
    }

    fn found(&self, new: &NewCompany, at: Timestamp) -> Result<(), DbFault> {
        let zone = new.time_zone.name();
        self.0.run(
            "INSERT INTO company
             (one, company_id, name, default_locale, brand_json, policy_json, version, created_at)
             VALUES (1, ?, ?, ?, '{}', '{}', 1, ?)",
            &[
                new.company.as_str().into(),
                new.name.as_str().into(),
                new.locale.as_str().into(),
                at.as_millisecond().into(),
            ],
        )?;
        self.0.run(
            "INSERT INTO merchants (merchant_id, name, currency, time_zone, tax_mode, state, created_at)
             VALUES (?, ?, ?, ?, 'none', 'setup', ?)",
            &[
                new.merchant.as_str().into(),
                new.name.as_str().into(),
                new.currency.to_string().as_str().into(),
                zone.into(),
                at.as_millisecond().into(),
            ],
        )?;
        self.0.run(
            "INSERT INTO studios
             (studio_id, style, merchant_id, slug, name, time_zone, locale, policy_json, state, created_at, version)
             VALUES (?, ?, ?, ?, ?, ?, ?, '{}', 'setup', ?, 1)",
            &[
                new.studio.as_str().into(),
                word(&new.studio_style)?,
                new.merchant.as_str().into(),
                new.studio_slug.as_str().into(),
                new.studio_name.as_str().into(),
                zone.into(),
                new.locale.as_str().into(),
                at.as_millisecond().into(),
            ],
        )?;
        Ok(())
    }

    fn get(&self) -> Result<Option<Company>, DbFault> {
        let found = self.0.rows(
            "SELECT name, default_locale, brand_json, version FROM company",
            &[],
            |row| {
                Ok(Company {
                    name: row.text("name")?,
                    default_locale: parsed(row, "default_locale")?,
                    brand: json(row, "brand_json")?,
                    version: number(row, "version")?,
                })
            },
        )?;
        Ok(found.into_iter().next())
    }

    fn studio_locales(&self) -> Result<Vec<Locale>, DbFault> {
        self.0.rows(
            "SELECT DISTINCT locale FROM studios WHERE state <> 'closed' ORDER BY locale",
            &[],
            |row| parsed(row, "locale"),
        )
    }

    fn time_zone(&self) -> Result<Zone, DbFault> {
        let found = self.0.rows(
            "SELECT time_zone FROM merchants ORDER BY created_at, merchant_id LIMIT 1",
            &[],
            |row| parsed(row, "time_zone"),
        )?;
        first(found).ok_or(DbFault::Corrupt {
            column: "time_zone",
        })
    }

    fn address(&self) -> Result<Option<String>, DbFault> {
        let found = self
            .0
            .rows("SELECT origin FROM own_address WHERE one = 1", &[], |row| {
                row.text("origin")
            })?;
        Ok(first(found))
    }

    fn set_address(&self, origin: &str) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO own_address (one, origin) VALUES (1, ?)
             ON CONFLICT (one) DO UPDATE SET origin = excluded.origin",
            &[origin.into()],
        )?;
        Ok(())
    }

    fn has_studio(&self, studio: &Id<Studio>) -> Result<bool, DbFault> {
        let found = self.0.rows(
            "SELECT 1 AS n FROM studios WHERE studio_id = ? AND state <> 'closed'",
            &[studio.as_str().into()],
            |row| row.int("n"),
        )?;
        Ok(!found.is_empty())
    }

    fn change(&self, company: &Company) -> Result<Saved, DbFault> {
        let brand = serde_json::to_string(&company.brand).map_err(|_| DbFault::TooLarge)?;
        let changed = self.0.run(
            "UPDATE company SET name = ?, default_locale = ?, brand_json = ?, version = version + 1
             WHERE version = ?",
            &[
                company.name.as_str().into(),
                company.default_locale.as_str().into(),
                brand.as_str().into(),
                i64::from(company.version).into(),
            ],
        )?;
        Ok(match changed {
            0 => Saved::SomeoneElseChangedIt,
            _ => Saved::Yes,
        })
    }
}
