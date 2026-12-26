//! Short links.

use jiff::Timestamp;
use openmind_core::id::Id;
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::experiments::{LinkRepo, LinkRow};

use super::SqlRepos;
use crate::columns::{at, first, maybe_parsed, number, parsed};

fn link(row: &dyn Row) -> Result<LinkRow, DbFault> {
    Ok(LinkRow {
        code: row.text("code")?,
        target: row.text("target")?,
        plan: maybe_parsed(row, "plan_id")?,
        source: parsed(row, "source")?,
        medium: parsed(row, "medium")?,
        clicks: number(row, "clicks")?,
    })
}

impl<S: Sql> LinkRepo for SqlRepos<'_, S> {
    fn list(&self) -> Result<Vec<LinkRow>, DbFault> {
        self.0.rows(
            "SELECT code, target, plan_id, source, medium, clicks FROM short_links
             ORDER BY created_at DESC, code",
            &[],
            link,
        )
    }

    fn get(&self, code: &str) -> Result<Option<LinkRow>, DbFault> {
        let found = self.0.rows(
            "SELECT code, target, plan_id, source, medium, clicks FROM short_links WHERE code = ?",
            &[code.into()],
            link,
        )?;
        Ok(first(found))
    }

    fn add(&self, link: &LinkRow, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO short_links (code, target, plan_id, source, medium, created_at)
             VALUES (?, ?, ?, ?, ?, ?)",
            &[
                link.code.as_str().into(),
                link.target.as_str().into(),
                link.plan.as_ref().map(Id::as_str).into(),
                link.source.as_str().into(),
                link.medium.as_str().into(),
                at(now),
            ],
        )?;
        Ok(())
    }

    fn lead_to(&self, code: &str, target: &str) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE short_links SET target = ? WHERE code = ?",
            &[target.into(), code.into()],
        )?;
        Ok(())
    }

    fn count_click(&self, code: &str) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE short_links SET clicks = clicks + 1 WHERE code = ?",
            &[code.into()],
        )?;
        Ok(())
    }
}
