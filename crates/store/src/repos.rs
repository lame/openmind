//! The SQL behind [`openmind_ports::repos`].

use jiff::Timestamp;
use openmind_core::access::Actor;
use openmind_core::locale::Locale;
use openmind_ports::database::{Database, DbFault, Row, Sql};
use openmind_ports::repos::{
    Company, CompanyRepo, DomainEvent, Ending, EventRepo, Receipt, ReceiptKey, ReceiptRepo, Repos,
    Saved, Store, Work,
};

/// [`Store`] over any database.
#[derive(Debug)]
pub struct SqlStore<D>(pub D);

enum Left {
    Undone,
    Db(DbFault),
}

impl From<DbFault> for Left {
    fn from(fault: DbFault) -> Self {
        Self::Db(fault)
    }
}

impl<D: Database> Store for SqlStore<D> {
    fn change(&self, work: Work<'_, Ending>) -> Result<(), DbFault> {
        let left = self.0.transact(|tx| match work(&SqlRepos(tx))? {
            Ending::Keep => Ok(()),
            Ending::Undo => Err(Left::Undone),
        });
        match left {
            Ok(()) | Err(Left::Undone) => Ok(()),
            Err(Left::Db(fault)) => Err(fault),
        }
    }

    fn look(&self, work: Work<'_, ()>) -> Result<(), DbFault> {
        self.0.look(|tx| work(&SqlRepos(tx)))
    }
}

struct SqlRepos<'a, S>(&'a S);

impl<S: Sql> Repos for SqlRepos<'_, S> {
    fn company(&self) -> &dyn CompanyRepo {
        self
    }
    fn events(&self) -> &dyn EventRepo {
        self
    }
    fn receipts(&self) -> &dyn ReceiptRepo {
        self
    }
}

fn locale(row: &dyn Row, column: &'static str) -> Result<Locale, DbFault> {
    row.text(column)?
        .parse()
        .map_err(|_| DbFault::Corrupt { column })
}

fn version(row: &dyn Row) -> Result<u32, DbFault> {
    u32::try_from(row.int("version")?).map_err(|_| DbFault::Corrupt { column: "version" })
}

impl<S: Sql> CompanyRepo for SqlRepos<'_, S> {
    fn get(&self) -> Result<Option<Company>, DbFault> {
        let found = self.0.rows(
            "SELECT name, default_locale, brand_json, version FROM company",
            &[],
            |row| {
                Ok(Company {
                    name: row.text("name")?,
                    default_locale: locale(row, "default_locale")?,
                    brand: serde_json::from_str(&row.text("brand_json")?).map_err(|_| {
                        DbFault::Corrupt {
                            column: "brand_json",
                        }
                    })?,
                    version: version(row)?,
                })
            },
        )?;
        Ok(found.into_iter().next())
    }

    fn studio_locales(&self) -> Result<Vec<Locale>, DbFault> {
        self.0.rows(
            "SELECT DISTINCT locale FROM studios WHERE state <> 'closed' ORDER BY locale",
            &[],
            |row| locale(row, "locale"),
        )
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

impl<S: Sql> EventRepo for SqlRepos<'_, S> {
    fn add(&self, event: DomainEvent, by: &Actor, at: Timestamp) -> Result<(), DbFault> {
        let (kind, subject, json) = match event {
            DomainEvent::CompanyChanged { version } => (
                "CompanyChanged",
                "company",
                serde_json::json!({ "version": version }).to_string(),
            ),
        };
        let (actor_kind, actor_id) = match by {
            Actor::Visitor => ("visitor", None),
            Actor::Person { id, .. } => ("person", Some(id.as_str())),
            Actor::Agent { grant, .. } => ("agent", Some(grant.as_str())),
        };
        self.0.run(
            "INSERT INTO events (kind, subject_kind, subject_id, actor_kind, actor_id, event_json, at)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
            &[
                kind.into(),
                subject.into(),
                subject.into(),
                actor_kind.into(),
                actor_id.into(),
                json.as_str().into(),
                at.as_millisecond().into(),
            ],
        )?;
        Ok(())
    }
}

impl<S: Sql> ReceiptRepo for SqlRepos<'_, S> {
    fn find(&self, key: &ReceiptKey) -> Result<Option<Receipt>, DbFault> {
        let found = self.0.rows(
            "SELECT command, request_hash, answer_json FROM command_receipts
             WHERE actor_key = ? AND idempotency_key = ?",
            &[
                key.actor.as_str().into(),
                key.idempotency_key.as_str().into(),
            ],
            |row| {
                Ok(Receipt {
                    command: row.text("command")?,
                    request_hash: row.text("request_hash")?,
                    answer_json: row.text("answer_json")?,
                })
            },
        )?;
        Ok(found.into_iter().next())
    }

    fn keep(&self, key: &ReceiptKey, receipt: &Receipt, at: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO command_receipts
             (actor_key, idempotency_key, command, request_hash, answer_json, at)
             VALUES (?, ?, ?, ?, ?, ?)",
            &[
                key.actor.as_str().into(),
                key.idempotency_key.as_str().into(),
                receipt.command.as_str().into(),
                receipt.request_hash.as_str().into(),
                receipt.answer_json.as_str().into(),
                at.as_millisecond().into(),
            ],
        )?;
        Ok(())
    }
}
