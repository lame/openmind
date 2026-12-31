//! Our customers.

use jiff::Timestamp;
use openmind_ports::database::{Database, DbFault, Sql};

use super::audit::note;
use super::overdue::standing_at;
use super::rows::{at, first, flag, text, time};
use super::{AccountRow, Book, BookFault, NewAccount, Refusal};
use crate::overdue::Standing;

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
                "INSERT INTO accounts
                 (account_id, company_name, owner_email, created_at, is_ours)
                 VALUES (?, ?, ?, ?, ?)",
                &[
                    text(&new.account_id),
                    text(&new.company_name),
                    text(&new.owner_email),
                    at(now),
                    flag(new.is_ours),
                ],
            )?;
            note(tx, asked_by, "account.add", Some(&new.account_id), now)?;
            Ok(())
        })
    }

    pub fn accounts(&self) -> Result<Vec<AccountRow>, BookFault> {
        self.database().look(|tx| {
            let found = tx.rows(
                "SELECT account_id, company_name, owner_email, created_at, is_ours, standing
                 FROM accounts ORDER BY created_at, account_id",
                &[],
                |row| read_account(row),
            )?;
            Ok(found)
        })
    }

    pub fn accounts_on(&self, today: jiff::civil::Date) -> Result<Vec<AccountRow>, BookFault> {
        self.database().look(|tx| {
            let mut found = tx.rows(
                "SELECT account_id, company_name, owner_email, created_at, is_ours, standing
                 FROM accounts ORDER BY created_at, account_id",
                &[],
                |row| read_account(row),
            )?;
            for row in &mut found {
                row.standing = standing_at(tx, &row.account_id, today)?;
            }
            Ok(found)
        })
    }
}

fn read_account(row: &dyn openmind_ports::database::Row) -> Result<AccountRow, DbFault> {
    let standing = match row.maybe_text("standing")? {
        Some(word) => Standing::read(&word).ok_or(DbFault::Corrupt { column: "standing" })?,
        None => Standing::Paid,
    };
    Ok(AccountRow {
        account_id: row.text("account_id")?,
        company_name: row.text("company_name")?,
        owner_email: row.text("owner_email")?,
        created_at: time(row, "created_at")?,
        is_ours: row.int("is_ours")? != 0,
        standing,
    })
}
