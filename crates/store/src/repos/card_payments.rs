//! Payments that go through a provider. They stand in one table with those that do not, such as cash.

use openmind_core::id::{Id, Merchant, Order, Payment, Person};
use openmind_ports::database::{DbFault, Row, Sql, SqlValue};
use openmind_ports::payments::ProviderPayment;
use openmind_ports::repos::card_payments::{CardPaymentRepo, CardPaymentRow};
use openmind_ports::repos::payment_box::{BoxCard, InBox};

use super::SqlRepos;
use crate::columns::{
    at, cents, chosen, first, maybe_at, maybe_parsed, maybe_time, number, parsed, time, word,
};

macro_rules! payments {
    ($rest:literal) => {
        concat!(
            "SELECT payment_id, order_id, merchant_id, amount_cents, platform_fee_base_cents, state,
               provider_ref, attempt, failure, created_at, settled_at, saved.payment_method_id, confirmation_token,
               box_payments.payment_method_id AS box_card, keeps_card, network_hash, reader_id
             FROM payments LEFT JOIN saved_card_payments AS saved USING (payment_id)
             LEFT JOIN box_payments USING (payment_id)
             LEFT JOIN reader_payments USING (payment_id) WHERE tender = 'card' AND ",
            $rest
        )
    };
}

fn payment(row: &dyn Row) -> Result<CardPaymentRow, DbFault> {
    let failure = row.maybe_text("failure")?;
    Ok(CardPaymentRow {
        id: parsed(row, "payment_id")?,
        order: parsed(row, "order_id")?,
        merchant: parsed(row, "merchant_id")?,
        amount: cents(row, "amount_cents")?,
        goods: cents(row, "platform_fee_base_cents")?,
        state: chosen(row, "state")?,
        provider: maybe_parsed(row, "provider_ref")?,
        attempt: number(row, "attempt")?,
        card: maybe_parsed(row, "payment_method_id")?,
        here: here(row)?,
        reader: maybe_parsed(row, "reader_id")?,
        failure: failure.map(|_| chosen(row, "failure")).transpose()?,
        created_at: time(row, "created_at")?,
        settled_at: maybe_time(row, "settled_at")?,
    })
}

fn here(row: &dyn Row) -> Result<Option<InBox>, DbFault> {
    let typed = maybe_parsed(row, "confirmation_token")?.map(BoxCard::Typed);
    let with = match typed {
        Some(typed) => Some(typed),
        None => maybe_parsed(row, "box_card")?.map(BoxCard::Saved),
    };
    let Some(with) = with else {
        return Ok(None);
    };
    Ok(Some(InBox {
        with,
        keeps_card: row.int("keeps_card")? != 0,
        network: row.maybe_text("network_hash")?,
    }))
}

fn failure(row: &CardPaymentRow) -> Result<SqlValue, DbFault> {
    row.failure.as_ref().map_or(Ok(SqlValue::Null), word)
}

impl<S: Sql> CardPaymentRepo for SqlRepos<'_, S> {
    fn add(&self, row: &CardPaymentRow) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO payments (payment_id, order_id, merchant_id, tender, amount_cents,
               platform_fee_base_cents, state, provider_ref, attempt, idempotency_key, failure,
               created_at, settled_at)
             VALUES (?1, ?2, ?3, 'card', ?4, ?5, ?6, ?7, ?8, ?1, ?9, ?10, ?11)",
            &[
                row.id.as_str().into(),
                row.order.as_str().into(),
                row.merchant.as_str().into(),
                row.amount.get().into(),
                row.goods.get().into(),
                word(&row.state)?,
                row.provider.as_ref().map(ProviderPayment::as_str).into(),
                i64::from(row.attempt).into(),
                failure(row)?,
                at(row.created_at),
                maybe_at(row.settled_at),
            ],
        )?;
        if let Some(card) = &row.card {
            self.0.run(
                "INSERT INTO saved_card_payments (payment_id, payment_method_id) VALUES (?, ?)",
                &[row.id.as_str().into(), card.as_str().into()],
            )?;
        }
        if let Some(reader) = &row.reader {
            self.0.run(
                "INSERT INTO reader_payments (payment_id, reader_id) VALUES (?, ?)",
                &[row.id.as_str().into(), reader.as_str().into()],
            )?;
        }
        if let Some(here) = &row.here {
            let (typed, saved) = match &here.with {
                BoxCard::Typed(typed) => (Some(typed.as_str()), None),
                BoxCard::Saved(card) => (None, Some(card.as_str())),
            };
            self.0.run(
                "INSERT INTO box_payments (payment_id, confirmation_token, payment_method_id,
                   keeps_card, network_hash)
                 VALUES (?, ?, ?, ?, ?)",
                &[
                    row.id.as_str().into(),
                    typed.into(),
                    saved.into(),
                    i64::from(here.keeps_card).into(),
                    here.network.as_deref().into(),
                ],
            )?;
        }
        Ok(())
    }

    fn get(&self, id: &Id<Payment>) -> Result<Option<CardPaymentRow>, DbFault> {
        let sql = payments!("payment_id = ?");
        Ok(first(self.0.rows(sql, &[id.as_str().into()], payment)?))
    }

    fn last_of(&self, order: &Id<Order>) -> Result<Option<CardPaymentRow>, DbFault> {
        let sql = payments!("order_id = ? ORDER BY attempt DESC LIMIT 1");
        Ok(first(self.0.rows(
            sql,
            &[order.as_str().into()],
            payment,
        )?))
    }

    fn last_in_box(&self, order: &Id<Order>) -> Result<Option<CardPaymentRow>, DbFault> {
        let sql = payments!(
            "order_id = ? AND payment_id IN (SELECT payment_id FROM box_payments)
             ORDER BY attempt DESC LIMIT 1"
        );
        Ok(first(self.0.rows(
            sql,
            &[order.as_str().into()],
            payment,
        )?))
    }

    fn by_provider(
        &self,
        merchant: &Id<Merchant>,
        known_as: &ProviderPayment,
    ) -> Result<Option<CardPaymentRow>, DbFault> {
        let sql = payments!("merchant_id = ? AND provider_ref = ?");
        let values = [merchant.as_str().into(), known_as.as_str().into()];
        Ok(first(self.0.rows(sql, &values, payment)?))
    }

    fn change(&self, row: &CardPaymentRow) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE payments SET state = ?, provider_ref = ?, failure = ?, settled_at = ?
             WHERE payment_id = ?",
            &[
                word(&row.state)?,
                row.provider.as_ref().map(ProviderPayment::as_str).into(),
                failure(row)?,
                maybe_at(row.settled_at),
                row.id.as_str().into(),
            ],
        )?;
        Ok(())
    }

    fn open_of(&self, merchant: &Id<Merchant>) -> Result<Vec<CardPaymentRow>, DbFault> {
        // The states of the index `one_open_payment`, so that only open payments are read.
        let sql = payments!(
            "merchant_id = ? AND state IN
               ('starting','needs_client','processing','cancelling','uncertain')"
        );
        self.0.rows(sql, &[merchant.as_str().into()], payment)
    }

    fn begun_by(&self, person: &Id<Person>) -> Result<u32, DbFault> {
        let found = self.0.rows(
            "SELECT count(*) AS n FROM orders
             WHERE buyer_id = ? AND state = 'awaiting_payment' AND channel = 'web'",
            &[person.as_str().into()],
            |row| number(row, "n"),
        )?;
        Ok(first(found).unwrap_or(0))
    }
}
