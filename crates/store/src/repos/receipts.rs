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
        self.0.run(
            "DELETE FROM command_receipts WHERE at <= (
               SELECT max(at) FROM (
                 SELECT at FROM command_receipts WHERE at < ? ORDER BY at LIMIT ?) AS oldest)",
            &[before.as_millisecond().into(), i64::from(most).into()],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use openmind_ports::database::Database as _;
    use openmind_testkit::sqlite::Sqlite;

    #[test]
    fn old_answers_go_some_at_a_time_and_the_others_stay() {
        let database = Sqlite::new().unwrap();
        let (steps, start) = (crate::migrations::ALL, Timestamp::UNIX_EPOCH);
        crate::migrations::migrate(&database, steps, start).unwrap();
        let gone = database.transact(|tx| {
            for at in 1..=7_i64 {
                let values = [(9 - at).into(), at.into()];
                let sql = "INSERT INTO command_receipts VALUES ('a', 'k' || ?, 'c', 'h', '{}', ?)";
                tx.run(sql, &values)?;
            }
            let receipts = SqlRepos(tx);
            let before = Timestamp::from_millisecond(6).unwrap();
            let forget = || ReceiptRepo::forget(&receipts, before, 2);
            let gone = [forget()?, forget()?, forget()?, forget()?];
            let left = tx.rows("SELECT at FROM command_receipts ORDER BY at", &[], |row| {
                row.int("at")
            })?;
            assert_eq!(left, [6, 7]);
            Ok::<_, DbFault>(gone)
        });
        assert_eq!(gone.unwrap(), [2, 2, 1, 0]);
    }
}
