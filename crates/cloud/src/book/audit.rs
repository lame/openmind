//! Who did what to the control plane.

use jiff::Timestamp;
use openmind_ports::database::{Database, DbFault, Sql, SqlValue};

use super::rows::{self, text, time};
use super::{AuditRow, Book, BookFault};

pub(crate) fn note(
    tx: &impl Sql,
    operator: &str,
    action: &str,
    subject: Option<&str>,
    at: Timestamp,
) -> Result<(), DbFault> {
    tx.run(
        "INSERT INTO operator_audit (operator, action, subject, at) VALUES (?, ?, ?, ?)",
        &[
            text(operator),
            text(action),
            subject.map_or(SqlValue::Null, text),
            rows::at(at),
        ],
    )?;
    Ok(())
}

impl<D: Database> Book<D> {
    /// Writes down what an operator did, for the control plane's own record.
    pub fn record(
        &self,
        operator: &str,
        action: &str,
        subject: Option<&str>,
        at: Timestamp,
    ) -> Result<(), BookFault> {
        self.database().transact(|tx| {
            note(tx, operator, action, subject, at)?;
            Ok(())
        })
    }

    pub fn audit(&self, at_most: u32) -> Result<Vec<AuditRow>, BookFault> {
        self.database().look(|tx| {
            let found = tx.rows(
                "SELECT audit_id, operator, action, subject, at
                 FROM operator_audit ORDER BY at DESC, audit_id DESC LIMIT ?",
                &[i64::from(at_most).into()],
                |row| {
                    Ok(AuditRow {
                        audit_id: row.int("audit_id")?,
                        operator: row.text("operator")?,
                        action: row.text("action")?,
                        subject: row.maybe_text("subject")?,
                        at: time(row, "at")?,
                    })
                },
            )?;
            Ok(found)
        })
    }
}
