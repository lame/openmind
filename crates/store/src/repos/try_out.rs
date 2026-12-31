//! What only a try-out studio keeps.

use jiff::Timestamp;
use openmind_ports::database::{DbFault, Sql};
use openmind_ports::repos::try_out::{TryOutMail, TryOutRepo};

use super::SqlRepos;
use crate::columns::{at, time};

impl<S: Sql> TryOutRepo for SqlRepos<'_, S> {
    fn is_one(&self) -> Result<bool, DbFault> {
        let found = self
            .0
            .rows("SELECT only_one FROM try_outs", &[], |_| Ok(()))?;
        Ok(!found.is_empty())
    }

    fn begin(&self, when: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO try_outs (only_one, made_at) VALUES (1, ?)",
            &[at(when)],
        )?;
        Ok(())
    }

    fn cards(&self) -> Result<Option<String>, DbFault> {
        let found = self
            .0
            .rows("SELECT known_json FROM try_out_cards", &[], |row| {
                row.text("known_json")
            })?;
        Ok(found.into_iter().next())
    }

    fn keep_cards(&self, known: &str) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO try_out_cards (only_one, known_json) VALUES (1, ?)
             ON CONFLICT (only_one) DO UPDATE SET known_json = excluded.known_json",
            &[known.into()],
        )?;
        Ok(())
    }

    fn keep_mail(&self, mail: &TryOutMail, most: u16) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO try_out_mails (to_email, subject, body, sent_at) VALUES (?, ?, ?, ?)",
            &[
                mail.to.as_str().into(),
                mail.subject.as_str().into(),
                mail.body.as_str().into(),
                at(mail.sent_at),
            ],
        )?;
        self.0.run(
            "DELETE FROM try_out_mails
             WHERE mail_no <= (SELECT max(mail_no) FROM try_out_mails) - ?",
            &[i64::from(most).into()],
        )?;
        Ok(())
    }

    fn mails(&self, to: &str, most: u16) -> Result<Vec<TryOutMail>, DbFault> {
        self.0.rows(
            "SELECT * FROM try_out_mails WHERE to_email = ? ORDER BY mail_no DESC LIMIT ?",
            &[to.into(), i64::from(most).into()],
            |row| {
                Ok(TryOutMail {
                    to: row.text("to_email")?,
                    subject: row.text("subject")?,
                    body: row.text("body")?,
                    sent_at: time(row, "sent_at")?,
                })
            },
        )
    }
}
