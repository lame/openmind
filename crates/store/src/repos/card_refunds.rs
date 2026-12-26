//! Refunds that a provider carries out. They stand in one table with those that staff only noted.

use openmind_core::id::{Id, Merchant, Payment, Refund};
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::payments::ProviderRefund;
use openmind_ports::repos::card_refunds::{CardRefundRepo, CardRefundRow};

use super::SqlRepos;
use crate::columns::{cents, chosen, first, maybe_parsed, parsed, time, word};

macro_rules! refunds {
    ($rest:literal) => {
        concat!(
            "SELECT r.refund_id, r.payment_id, r.amount_cents, r.state, r.provider_ref,
               r.created_at, t.order_line_id, t.unearned_cents, t.earned_cents
             FROM refunds AS r JOIN refund_parts AS t USING (refund_id)
             JOIN payments AS p USING (payment_id)
             WHERE p.tender = 'card' AND r.destination = 'original' AND ",
            $rest
        )
    };
}

fn refund(row: &dyn Row) -> Result<CardRefundRow, DbFault> {
    Ok(CardRefundRow {
        id: parsed(row, "refund_id")?,
        payment: parsed(row, "payment_id")?,
        line: maybe_parsed(row, "order_line_id")?,
        amount: cents(row, "amount_cents")?,
        unearned: cents(row, "unearned_cents")?,
        earned: cents(row, "earned_cents")?,
        state: chosen(row, "state")?,
        provider: maybe_parsed(row, "provider_ref")?,
        created_at: time(row, "created_at")?,
    })
}

impl<S: Sql> CardRefundRepo for SqlRepos<'_, S> {
    fn get(&self, id: &Id<Refund>) -> Result<Option<CardRefundRow>, DbFault> {
        let sql = refunds!("r.refund_id = ?");
        Ok(first(self.0.rows(sql, &[id.as_str().into()], refund)?))
    }

    fn of_payment(&self, payment: &Id<Payment>) -> Result<Vec<CardRefundRow>, DbFault> {
        let sql = refunds!("r.payment_id = ? ORDER BY r.rowid");
        self.0.rows(sql, &[payment.as_str().into()], refund)
    }

    fn change(&self, row: &CardRefundRow) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE refunds SET state = ?, provider_ref = ? WHERE refund_id = ?",
            &[
                word(&row.state)?,
                row.provider.as_ref().map(ProviderRefund::as_str).into(),
                row.id.as_str().into(),
            ],
        )?;
        Ok(())
    }

    fn any_open(&self, merchant: &Id<Merchant>) -> Result<bool, DbFault> {
        let found = self.0.rows(
            "SELECT EXISTS (SELECT 1 FROM refunds AS r JOIN payments AS p USING (payment_id)
               WHERE p.merchant_id = ? AND r.state IN ('starting','processing','uncertain'))
               AS found",
            &[merchant.as_str().into()],
            |row| Ok(row.int("found")? != 0),
        )?;
        Ok(first(found).unwrap_or(false))
    }
}
