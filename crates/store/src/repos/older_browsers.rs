//! Browsers whose connection a quantum computer could open later.

use jiff::civil::Date;
use openmind_contract::older_browsers::BrowserDay;
use openmind_core::connection::{BrowserOf, Connection, OlderClients};
use openmind_ports::database::{DbFault, Sql};
use openmind_ports::repos::older_browsers::OlderBrowserRepo;

use super::SqlRepos;
use crate::columns::{chosen, first, number, word};

impl<S: Sql> OlderBrowserRepo for SqlRepos<'_, S> {
    fn clients(&self) -> Result<OlderClients, DbFault> {
        let sql = "SELECT clients FROM older_browsers";
        let set = self.0.rows(sql, &[], |row| chosen(row, "clients"))?;
        Ok(first(set).unwrap_or_default())
    }

    fn set_clients(&self, clients: OlderClients) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO older_browsers (one, clients) VALUES (1, ?)
             ON CONFLICT DO UPDATE SET clients = excluded.clients",
            &[word(&clients)?],
        )?;
        Ok(())
    }

    fn note(&self, day: Date, of: BrowserOf, connection: Connection) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO browser_days (on_day, of, connection, times) VALUES (?, ?, ?, 1)
             ON CONFLICT DO UPDATE SET times = times + 1",
            &[
                day.to_string().as_str().into(),
                word(&of)?,
                word(&connection)?,
            ],
        )?;
        Ok(())
    }

    fn days(&self, since: Date) -> Result<Vec<BrowserDay>, DbFault> {
        self.0.rows(
            "SELECT on_day, of,
               coalesce(sum(times) FILTER (WHERE connection = 'post_quantum'), 0) AS post_quantum,
               coalesce(sum(times) FILTER (WHERE connection = 'older'), 0) AS older,
               coalesce(sum(times) FILTER (WHERE connection = 'unknown'), 0) AS unknown
             FROM browser_days WHERE on_day >= ? GROUP BY on_day, of ORDER BY on_day DESC, of",
            &[since.to_string().as_str().into()],
            |row| {
                Ok(BrowserDay {
                    on: row.text("on_day")?,
                    of: chosen(row, "of")?,
                    post_quantum: number(row, "post_quantum")?,
                    older: number(row, "older")?,
                    unknown: number(row, "unknown")?,
                })
            },
        )
    }

    fn forget(&self, before: Date) -> Result<(), DbFault> {
        let sql = "DELETE FROM browser_days WHERE on_day < ?";
        self.0.run(sql, &[before.to_string().as_str().into()])?;
        Ok(())
    }
}
