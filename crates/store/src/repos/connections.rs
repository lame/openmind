//! The accounts of other services that the company has connected.

use jiff::Timestamp;
use openmind_core::card_account::PublicKey;
use openmind_core::id::{Connection, Id, Merchant};
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::connections::{AccountRow, ConnectionRepo, OldAccountRow};

use super::SqlRepos;
use crate::columns::{at, chosen, first, parsed, word};

fn account(row: &dyn Row) -> Result<AccountRow, DbFault> {
    let column = "outside_account";
    let public = PublicKey::read(&row.text(column)?);
    Ok(AccountRow {
        id: parsed(row, "connection_id")?,
        merchant: parsed(row, "merchant_id")?,
        public: public.ok_or(DbFault::Corrupt { column })?,
        sealed: row.maybe_text("credentials_sealed")?,
        state: chosen(row, "state")?,
    })
}

fn old_account(row: &dyn Row) -> Result<OldAccountRow, DbFault> {
    Ok(OldAccountRow {
        id: parsed(row, "connection_id")?,
        merchant: parsed(row, "merchant_id")?,
        source: chosen(row, "service")?,
        site: row.text("outside_account")?,
        sealed: row.maybe_text("credentials_sealed")?,
        state: chosen(row, "state")?,
    })
}

impl<S: Sql> ConnectionRepo for SqlRepos<'_, S> {
    fn old_account(&self, merchant: &Id<Merchant>) -> Result<Option<OldAccountRow>, DbFault> {
        let found = self.0.rows(
            "SELECT connection_id, service, merchant_id, outside_account, credentials_sealed, state
             FROM connections INDEXED BY one_old_system
             WHERE merchant_id = ? AND service IN ('mindbody','arketa') AND state <> 'removed'",
            &[merchant.as_str().into()],
            old_account,
        )?;
        Ok(first(found))
    }

    fn old_account_by(&self, id: &Id<Connection>) -> Result<Option<OldAccountRow>, DbFault> {
        let found = self.0.rows(
            "SELECT connection_id, service, merchant_id, outside_account, credentials_sealed, state
             FROM connections
             WHERE connection_id = ? AND service IN ('mindbody','arketa')",
            &[id.as_str().into()],
            old_account,
        )?;
        Ok(first(found))
    }

    fn keep_old_account(&self, row: &OldAccountRow, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO connections (connection_id, service, merchant_id, outside_account,
               credentials_sealed, via, state, switches_json, created_at)
             VALUES (?, ?, ?, ?, ?, 'key', ?, '{}', ?)
             ON CONFLICT (connection_id) DO UPDATE SET
               outside_account = excluded.outside_account,
               credentials_sealed = excluded.credentials_sealed, state = excluded.state",
            &[
                row.id.as_str().into(),
                word(&row.source)?,
                row.merchant.as_str().into(),
                row.site.as_str().into(),
                row.sealed.as_deref().into(),
                word(&row.state)?,
                at(now),
            ],
        )?;
        Ok(())
    }

    fn card_accounts(&self) -> Result<Vec<AccountRow>, DbFault> {
        self.0.rows(
            "SELECT connection_id, merchant_id, outside_account, credentials_sealed, state
             FROM connections WHERE service = 'stripe' AND state <> 'removed'
             ORDER BY connection_id",
            &[],
            account,
        )
    }

    fn last_card_account(&self, merchant: &Id<Merchant>) -> Result<Option<AccountRow>, DbFault> {
        Ok(first(self.card_accounts_of(merchant)?))
    }

    fn card_accounts_of(&self, merchant: &Id<Merchant>) -> Result<Vec<AccountRow>, DbFault> {
        self.0.rows(
            "SELECT connection_id, merchant_id, outside_account, credentials_sealed, state
             FROM connections WHERE service = 'stripe' AND merchant_id = ? ORDER BY rowid DESC",
            &[merchant.as_str().into()],
            account,
        )
    }

    fn card_account(&self, id: &Id<Connection>) -> Result<Option<AccountRow>, DbFault> {
        let found = self.0.rows(
            "SELECT connection_id, merchant_id, outside_account, credentials_sealed, state
             FROM connections WHERE service = 'stripe' AND connection_id = ?",
            &[id.as_str().into()],
            account,
        )?;
        Ok(first(found))
    }

    fn keep_card_account(&self, row: &AccountRow, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO connections (connection_id, service, merchant_id, outside_account,
               credentials_sealed, via, state, switches_json, created_at)
             VALUES (?, 'stripe', ?, ?, ?, 'key', ?, '{}', ?)
             ON CONFLICT (connection_id) DO UPDATE SET
               outside_account = excluded.outside_account,
               credentials_sealed = excluded.credentials_sealed, state = excluded.state",
            &[
                row.id.as_str().into(),
                row.merchant.as_str().into(),
                row.public.as_str().into(),
                row.sealed.as_deref().into(),
                word(&row.state)?,
                at(now),
            ],
        )?;
        Ok(())
    }
}
