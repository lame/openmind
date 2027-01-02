//! The cards that people let a merchant keep.

use jiff::Timestamp;
use openmind_core::id::{Id, Merchant, PaymentMethod, Person};
use openmind_ports::database::{DbFault, Row, Sql, SqlValue};
use openmind_ports::payments::ProviderCustomer;
use openmind_ports::repos::saved_cards::{CardState, Payer, SavedCardRepo, SavedCardRow};

use super::SqlRepos;
use crate::columns::{at, first, parsed};

macro_rules! cards {
    ($rest:literal) => {
        concat!(
            "SELECT payment_method_id, person_id, merchant_id, provider_ref, brand, last4, expires,
               is_default, state
             FROM payment_methods WHERE kind = 'card' AND ",
            $rest
        )
    };
}

/// Whether `$who` has a card that can be used, or is known to the provider and nobody read yet which
/// cards there are.
macro_rules! may_have_card {
    ($who:literal) => {
        concat!(
            "(EXISTS (SELECT 1 FROM payment_methods WHERE state = 'usable' AND person_id = ",
            $who,
            ") OR EXISTS (SELECT 1 FROM payment_customers AS known WHERE known.person_id = ",
            $who,
            " AND known.read_at IS NULL))"
        )
    };
}
pub(super) use may_have_card;

macro_rules! works_here {
    ($who:literal) => {
        concat!(
            "EXISTS (SELECT 1 FROM role_grants AS works WHERE works.revoked_at IS NULL
                AND works.person_id = ",
            $who,
            ")"
        )
    };
}
pub(super) use works_here;

/// Whether an address that was written down later does not open the account of `$who`.
macro_rules! is_shut {
    ($who:literal) => {
        concat!(
            "(",
            $crate::repos::saved_cards::may_have_card!($who),
            " OR EXISTS (SELECT 1 FROM form_answers AS kept WHERE kept.answers_sealed IS NOT NULL
                AND kept.person_id = ",
            $who,
            ") OR EXISTS (SELECT 1 FROM form_answers AS kept WHERE kept.answers_sealed IS NOT NULL
                AND kept.signed_by = ",
            $who,
            ") OR EXISTS (SELECT 1 FROM form_answers AS kept JOIN form_pages USING (form_answer_id)
                WHERE kept.person_id = ",
            $who,
            ") OR ",
            $crate::repos::saved_cards::works_here!($who),
            ")"
        )
    };
}
pub(super) use is_shut;

fn card(row: &dyn Row) -> Result<SavedCardRow, DbFault> {
    Ok(SavedCardRow {
        id: parsed(row, "payment_method_id")?,
        payer: Payer {
            person: parsed(row, "person_id")?,
            merchant: parsed(row, "merchant_id")?,
        },
        known_as: parsed(row, "provider_ref")?,
        brand: row.text("brand")?,
        last4: row.text("last4")?,
        expires: row.maybe_text("expires")?,
        is_default: row.int("is_default")? != 0,
        state: state_of(&row.text("state")?)?,
    })
}

fn state_of(word: &str) -> Result<CardState, DbFault> {
    match word {
        "usable" => Ok(CardState::Usable),
        "expired" => Ok(CardState::Gone),
        "removed" => Ok(CardState::Removed),
        _ => Err(DbFault::Corrupt { column: "state" }),
    }
}

fn state(card: &SavedCardRow) -> SqlValue {
    match card.state {
        CardState::Usable => "usable",
        CardState::Gone => "expired",
        CardState::Removed => "removed",
    }
    .into()
}

impl<S: Sql> SavedCardRepo for SqlRepos<'_, S> {
    fn customer(&self, payer: &Payer) -> Result<Option<ProviderCustomer>, DbFault> {
        let found = self.0.rows(
            "SELECT provider_customer FROM payment_customers
             WHERE person_id = ? AND merchant_id = ?",
            &[payer.person.as_str().into(), payer.merchant.as_str().into()],
            |row| parsed(row, "provider_customer"),
        )?;
        Ok(first(found))
    }

    fn keep_customer(&self, payer: &Payer, customer: &ProviderCustomer) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO payment_customers (person_id, merchant_id, provider_customer)
             VALUES (?, ?, ?) ON CONFLICT (person_id, merchant_id) DO NOTHING",
            &[
                payer.person.as_str().into(),
                payer.merchant.as_str().into(),
                customer.as_str().into(),
            ],
        )?;
        Ok(())
    }

    fn forget_customer(&self, payer: &Payer) -> Result<(), DbFault> {
        let who = [payer.person.as_str().into(), payer.merchant.as_str().into()];
        self.0.run(
            "DELETE FROM payment_methods WHERE person_id = ? AND merchant_id = ?",
            &who,
        )?;
        self.0.run(
            "DELETE FROM payment_customers WHERE person_id = ? AND merchant_id = ?",
            &who,
        )?;
        Ok(())
    }

    fn forget_customers(&self, person: &Id<Person>) -> Result<(), DbFault> {
        self.0.run(
            "DELETE FROM payment_customers WHERE person_id = ?",
            &[person.as_str().into()],
        )?;
        Ok(())
    }

    fn note_read(&self, payer: &Payer, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE payment_customers SET read_at = ? WHERE person_id = ? AND merchant_id = ?",
            &[
                at(now),
                payer.person.as_str().into(),
                payer.merchant.as_str().into(),
            ],
        )?;
        Ok(())
    }

    fn note_unread(&self, payer: &Payer) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE payment_customers SET read_at = NULL WHERE person_id = ? AND merchant_id = ?",
            &[payer.person.as_str().into(), payer.merchant.as_str().into()],
        )?;
        Ok(())
    }

    fn forget_all(&self, merchant: &Id<Merchant>) -> Result<(), DbFault> {
        let whose = [merchant.as_str().into()];
        self.0.run(
            "DELETE FROM payment_customers WHERE merchant_id = ?",
            &whose,
        )?;
        self.0.run(
            "UPDATE payment_methods SET state = 'removed', is_default = 0 WHERE merchant_id = ?",
            &whose,
        )?;
        Ok(())
    }

    fn without_card(&self, merchant: &Id<Merchant>, most: u32) -> Result<Vec<Id<Person>>, DbFault> {
        self.0.rows(
            "SELECT person_id FROM payment_customers AS c WHERE merchant_id = ? AND NOT EXISTS (
               SELECT 1 FROM payment_methods AS m WHERE m.person_id = c.person_id
                 AND m.merchant_id = c.merchant_id AND m.state = 'usable')
             LIMIT ?",
            &[merchant.as_str().into(), i64::from(most).into()],
            |row| parsed(row, "person_id"),
        )
    }

    fn add(&self, new: &SavedCardRow) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO payment_methods (payment_method_id, person_id, merchant_id, provider_ref,
               kind, brand, last4, expires, is_default, state)
             VALUES (?, ?, ?, ?, 'card', ?, ?, ?, ?, ?)",
            &[
                new.id.as_str().into(),
                new.payer.person.as_str().into(),
                new.payer.merchant.as_str().into(),
                new.known_as.as_str().into(),
                new.brand.as_str().into(),
                new.last4.as_str().into(),
                new.expires.as_deref().into(),
                i64::from(new.is_default).into(),
                state(new),
            ],
        )?;
        Ok(())
    }

    fn change(&self, card: &SavedCardRow) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE payment_methods SET brand = ?, last4 = ?, expires = ?, is_default = ?, state = ?
             WHERE payment_method_id = ?",
            &[
                card.brand.as_str().into(),
                card.last4.as_str().into(),
                card.expires.as_deref().into(),
                i64::from(card.is_default).into(),
                state(card),
                card.id.as_str().into(),
            ],
        )?;
        Ok(())
    }

    fn get(&self, id: &Id<PaymentMethod>) -> Result<Option<SavedCardRow>, DbFault> {
        let sql = cards!("payment_method_id = ?");
        Ok(first(self.0.rows(sql, &[id.as_str().into()], card)?))
    }

    fn of(&self, person: &Id<Person>) -> Result<Vec<SavedCardRow>, DbFault> {
        let sql = cards!("person_id = ? ORDER BY rowid DESC");
        self.0.rows(sql, &[person.as_str().into()], card)
    }
}
