//! The answers of commands that ran.

use jiff::Timestamp;
use openmind_ports::database::{DbFault, Sql};
use openmind_ports::repos::{Receipt, ReceiptKey, ReceiptRepo};

use super::SqlRepos;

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

    fn forget(&self, before: Timestamp, most: u32) -> Result<u64, DbFault> {
        let before = before.as_millisecond();
        // By where the last of them lies, because a list of their keys would be held against each row.
        let some = self.0.run(
            "DELETE FROM command_receipts WHERE at < ? AND (actor_key, idempotency_key) <= (
               SELECT actor_key, idempotency_key FROM command_receipts WHERE at < ?
               ORDER BY actor_key, idempotency_key LIMIT 1 OFFSET ?)",
            &[
                before.into(),
                before.into(),
                i64::from(most.saturating_sub(1)).into(),
            ],
        )?;
        if some > 0 {
            return Ok(some);
        }
        // Fewer are left.
        self.0.run(
            "DELETE FROM command_receipts WHERE at < ?",
            &[before.into()],
        )
    }
}
