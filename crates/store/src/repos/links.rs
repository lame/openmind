//! Short links.

use jiff::Timestamp;
use openmind_core::id::Id;
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::experiments::{LinkRepo, LinkRow};

use super::SqlRepos;
use crate::columns::{at, first, maybe_parsed, number, parsed};

macro_rules! links {
    ($rest:literal) => {
        concat!(
            "SELECT l.code, l.target, l.plan_id, l.source, l.medium, l.clicks, d.discount_id,
               d.code AS discount
             FROM short_links AS l LEFT JOIN link_codes AS c ON c.code = l.code
             LEFT JOIN discounts AS d USING (discount_id) ",
            $rest
        )
    };
}

fn link(row: &dyn Row) -> Result<LinkRow, DbFault> {
    Ok(LinkRow {
        code: row.text("code")?,
        target: row.text("target")?,
        plan: maybe_parsed(row, "plan_id")?,
        source: parsed(row, "source")?,
        medium: parsed(row, "medium")?,
        discount: maybe_parsed(row, "discount_id")?.zip(maybe_parsed(row, "discount")?),
        clicks: number(row, "clicks")?,
    })
}

impl<S: Sql> LinkRepo for SqlRepos<'_, S> {
    fn list(&self) -> Result<Vec<LinkRow>, DbFault> {
        self.0
            .rows(links!("ORDER BY l.created_at DESC, l.code"), &[], link)
    }

    fn get(&self, code: &str) -> Result<Option<LinkRow>, DbFault> {
        let found = self
            .0
            .rows(links!("WHERE l.code = ?"), &[code.into()], link)?;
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
        if let Some((discount, _)) = &link.discount {
            self.0.run(
                "INSERT INTO link_codes (code, discount_id) VALUES (?, ?)",
                &[link.code.as_str().into(), discount.as_str().into()],
            )?;
        }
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
