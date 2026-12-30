//! Our customers.

use jiff::Timestamp;
use openmind_ports::database::{Database, Sql};

use super::audit::note;
use super::rows::{at, first, text, time};
use super::{AccountRow, Book, BookFault, NewAccount, Refusal};

fn is_good_email(email: &str) -> bool {
    let mut parts = email.split('@');
    let left = parts.next();
    let right = parts.next();
    let is_one = parts.next().is_none();
    let is_text = |part: Option<&str>| part.is_some_and(|part| !part.trim().is_empty());
    is_one && is_text(left) && is_text(right)
}

fn is_good_account(new: &NewAccount) -> bool {
    !new.company_name.trim().is_empty() && is_good_email(&new.owner_email)
}

impl<D: Database> Book<D> {
    pub fn add_account(
        &self,
        new: &NewAccount,
        asked_by: &str,
        now: Timestamp,
    ) -> Result<(), BookFault> {
        self.database().transact(|tx| {
            if !is_good_account(new) {
                return Err(Refusal::AccountNotGood.into());
            }
            let taken = tx.rows(
                "SELECT 1 AS n FROM accounts WHERE owner_email = ? COLLATE NOCASE",
                &[text(&new.owner_email)],
                |row| row.int("n"),
            )?;
            if first(taken).is_some() {
                return Err(Refusal::EmailTaken.into());
            }
            tx.run(
                "INSERT INTO accounts (account_id, company_name, owner_email, created_at)
                 VALUES (?, ?, ?, ?)",
                &[
                    text(&new.account_id),
                    text(&new.company_name),
                    text(&new.owner_email),
                    at(now),
                ],
            )?;
            note(tx, asked_by, "account.add", Some(&new.account_id), now)?;
            Ok(())
        })
    }

    pub fn accounts(&self) -> Result<Vec<AccountRow>, BookFault> {
        self.database().look(|tx| {
            let found = tx.rows(
                "SELECT account_id, company_name, owner_email, created_at
                 FROM accounts ORDER BY created_at, account_id",
                &[],
                |row| {
                    Ok(AccountRow {
                        account_id: row.text("account_id")?,
                        company_name: row.text("company_name")?,
                        owner_email: row.text("owner_email")?,
                        created_at: time(row, "created_at")?,
                    })
                },
            )?;
            Ok(found)
        })
    }
}
