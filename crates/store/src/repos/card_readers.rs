//! The card readers that stand on the counters of the studios.

use jiff::Timestamp;
use openmind_core::id::{CardReader, Id, Merchant};
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::card_readers::{CardReaderRepo, CardReaderRow};

use super::SqlRepos;
use crate::columns::{at, first, maybe_at, maybe_time, parsed};

fn reader(row: &dyn Row) -> Result<CardReaderRow, DbFault> {
    Ok(CardReaderRow {
        id: parsed(row, "reader_id")?,
        merchant: parsed(row, "merchant_id")?,
        studio: parsed(row, "studio_id")?,
        known_as: parsed(row, "provider_ref")?,
        name: row.text("name")?,
        removed_at: maybe_time(row, "removed_at")?,
    })
}

impl<S: Sql> CardReaderRepo for SqlRepos<'_, S> {
    fn place(&self, row: &CardReaderRow, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO card_readers
               (reader_id, merchant_id, studio_id, provider_ref, name, placed_at, removed_at)
             VALUES (?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT (reader_id) DO UPDATE SET studio_id = excluded.studio_id,
               name = excluded.name, removed_at = excluded.removed_at",
            &[
                row.id.as_str().into(),
                row.merchant.as_str().into(),
                row.studio.as_str().into(),
                row.known_as.as_str().into(),
                row.name.as_str().into(),
                at(now),
                maybe_at(row.removed_at),
            ],
        )?;
        Ok(())
    }

    fn get(&self, id: &Id<CardReader>) -> Result<Option<CardReaderRow>, DbFault> {
        let sql = "SELECT * FROM card_readers WHERE reader_id = ?";
        Ok(first(self.0.rows(sql, &[id.as_str().into()], reader)?))
    }

    fn of_merchant(&self, merchant: &Id<Merchant>) -> Result<Vec<CardReaderRow>, DbFault> {
        let sql = "SELECT * FROM card_readers WHERE merchant_id = ? AND removed_at IS NULL
             ORDER BY name, reader_id";
        self.0.rows(sql, &[merchant.as_str().into()], reader)
    }

    fn is_at_work(&self, id: &Id<CardReader>) -> Result<bool, DbFault> {
        let found = self.0.rows(
            "SELECT 1 FROM reader_payments JOIN payments USING (payment_id)
             WHERE reader_id = ? AND state IN
               ('starting','needs_client','processing','cancelling','uncertain') LIMIT 1",
            &[id.as_str().into()],
            |_| Ok(()),
        )?;
        Ok(!found.is_empty())
    }

    fn remove_all(&self, merchant: &Id<Merchant>, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE card_readers SET removed_at = ? WHERE merchant_id = ? AND removed_at IS NULL",
            &[at(now), merchant.as_str().into()],
        )?;
        Ok(())
    }
}
