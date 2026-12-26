//! What was read of the balance that a provider keeps for a merchant.

use jiff::Timestamp;
use openmind_core::balance::{BalanceLine, Share};
use openmind_core::id::{Connection, Id, Merchant, Payment, Payout};
use openmind_core::money::Cents;
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::payments::{ProviderMove, ProviderPayout};
use openmind_ports::repos::balance::{BalanceRepo, LineRow, OddLine, PayoutRow, Reading};
use openmind_ports::service::SafeCode;

use super::SqlRepos;
use crate::columns::{at, cents, chosen, first, maybe_parsed, parsed, time, word};

fn share(row: &dyn Row) -> Result<Share, DbFault> {
    Ok(Share {
        books: cents(row, "books_cents")?,
        elsewhere: cents(row, "elsewhere_cents")?,
    })
}

macro_rules! lines {
    ($rest:literal) => {
        concat!(
            "SELECT l.merchant_id, l.provider_ref, l.at, l.kind, l.provider_word, l.currency,
               l.amount_cents, l.processing_fee_cents, l.platform_fee_cents, l.books_cents,
               l.elsewhere_cents, l.payment_id, l.payout_id, p.order_id
             FROM balance_lines AS l LEFT JOIN payments AS p USING (payment_id) WHERE ",
            $rest
        )
    };
}

fn line(row: &dyn Row) -> Result<LineRow, DbFault> {
    let word = row.maybe_text("provider_word")?;
    Ok(LineRow {
        merchant: parsed(row, "merchant_id")?,
        known_as: parsed(row, "provider_ref")?,
        at: time(row, "at")?,
        line: BalanceLine {
            kind: chosen(row, "kind")?,
            amount: cents(row, "amount_cents")?,
            processing_fee: cents(row, "processing_fee_cents")?,
            platform_fee: cents(row, "platform_fee_cents")?,
        },
        word: word.as_deref().and_then(SafeCode::read),
        currency: parsed(row, "currency")?,
        share: share(row)?,
        payment: maybe_parsed(row, "payment_id")?,
        payout: maybe_parsed(row, "payout_id")?,
    })
}

fn payout(row: &dyn Row) -> Result<PayoutRow, DbFault> {
    Ok(PayoutRow {
        id: parsed(row, "payout_id")?,
        merchant: parsed(row, "merchant_id")?,
        known_as: parsed(row, "provider_ref")?,
        amount: cents(row, "amount_cents")?,
        arrives_on: parsed(row, "arrives_on")?,
        has_failed: row.text("state")? == "failed",
    })
}

impl<S: Sql> BalanceRepo for SqlRepos<'_, S> {
    fn reading(&self, account: &Id<Connection>) -> Result<Option<Reading>, DbFault> {
        let found = self.0.rows(
            "SELECT read_from, read_until, books_cents, elsewhere_cents FROM balance_reads
             WHERE connection_id = ?",
            &[account.as_str().into()],
            |row| {
                Ok(Reading {
                    from: time(row, "read_from")?,
                    until: time(row, "read_until")?,
                    held: share(row)?,
                })
            },
        )?;
        Ok(first(found))
    }

    fn keep_reading(&self, account: &Id<Connection>, reading: &Reading) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO balance_reads (connection_id, read_from, read_until, books_cents,
               elsewhere_cents)
             VALUES (?, ?, ?, ?, ?)
             ON CONFLICT (connection_id) DO UPDATE SET read_until = excluded.read_until,
               books_cents = excluded.books_cents, elsewhere_cents = excluded.elsewhere_cents",
            &[
                account.as_str().into(),
                at(reading.from),
                at(reading.until),
                reading.held.books.get().into(),
                reading.held.elsewhere.get().into(),
            ],
        )?;
        Ok(())
    }

    fn has(&self, merchant: &Id<Merchant>, line: &ProviderMove) -> Result<bool, DbFault> {
        let found = self.0.rows(
            "SELECT 1 AS found FROM balance_lines WHERE merchant_id = ? AND provider_ref = ?",
            &[merchant.as_str().into(), line.as_str().into()],
            |row| row.int("found"),
        )?;
        Ok(!found.is_empty())
    }

    fn add(&self, row: &LineRow) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO balance_lines (merchant_id, provider_ref, at, kind, provider_word,
               currency, amount_cents, processing_fee_cents, platform_fee_cents, books_cents,
               elsewhere_cents, payment_id, payout_id)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                row.merchant.as_str().into(),
                row.known_as.as_str().into(),
                at(row.at),
                word(&row.line.kind)?,
                row.word.as_ref().map(SafeCode::as_str).into(),
                row.currency.to_string().as_str().into(),
                row.line.amount.get().into(),
                row.line.processing_fee.get().into(),
                row.line.platform_fee.get().into(),
                row.share.books.get().into(),
                row.share.elsewhere.get().into(),
                row.payment.as_ref().map(Id::as_str).into(),
                row.payout.as_ref().map(Id::as_str).into(),
            ],
        )?;
        Ok(())
    }

    fn keep_fees(&self, payment: &Id<Payment>, line: &BalanceLine) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE payments SET fee_cents = ?, platform_fee_cents = ? WHERE payment_id = ?",
            &[
                line.processing_fee.get().into(),
                line.platform_fee.get().into(),
                payment.as_str().into(),
            ],
        )?;
        Ok(())
    }

    fn payout(
        &self,
        merchant: &Id<Merchant>,
        known_as: &ProviderPayout,
    ) -> Result<Option<PayoutRow>, DbFault> {
        let found = self.0.rows(
            "SELECT payout_id, merchant_id, provider_ref, amount_cents, arrives_on, state
             FROM payouts WHERE merchant_id = ? AND provider_ref = ?",
            &[merchant.as_str().into(), known_as.as_str().into()],
            payout,
        )?;
        Ok(first(found))
    }

    fn add_payout(&self, row: &PayoutRow) -> Result<(), DbFault> {
        // Whether it is there by now is told by its day.
        let state = if row.has_failed {
            "failed"
        } else {
            "on_the_way"
        };
        self.0.run(
            "INSERT INTO payouts (payout_id, merchant_id, provider_ref, amount_cents, arrives_on,
               state) VALUES (?, ?, ?, ?, ?, ?)",
            &[
                row.id.as_str().into(),
                row.merchant.as_str().into(),
                row.known_as.as_str().into(),
                row.amount.get().into(),
                row.arrives_on.to_string().as_str().into(),
                state.into(),
            ],
        )?;
        Ok(())
    }

    fn payout_failed(&self, id: &Id<Payout>) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE payouts SET state = 'failed' WHERE payout_id = ?",
            &[id.as_str().into()],
        )?;
        Ok(())
    }

    fn line_of(&self, payout: &Id<Payout>) -> Result<Option<LineRow>, DbFault> {
        let sql = lines!("l.payout_id = ? ORDER BY l.at, l.provider_ref LIMIT 1");
        Ok(first(self.0.rows(sql, &[payout.as_str().into()], line)?))
    }

    fn payouts(
        &self,
        merchant: &Id<Merchant>,
        most: u32,
    ) -> Result<Vec<(PayoutRow, Cents)>, DbFault> {
        self.0.rows(
            "SELECT o.payout_id, o.merchant_id, o.provider_ref, o.amount_cents, o.arrives_on,
               o.state, (SELECT CASE WHEN l.amount_cents = o.amount_cents THEN l.elsewhere_cents
                 ELSE -l.elsewhere_cents END FROM balance_lines AS l
                 WHERE l.payout_id = o.payout_id ORDER BY l.at, l.provider_ref LIMIT 1)
                 AS elsewhere_cents
             FROM payouts AS o WHERE o.merchant_id = ?
             ORDER BY o.arrives_on DESC, o.payout_id DESC LIMIT ?",
            &[merchant.as_str().into(), i64::from(most).into()],
            |row| Ok((payout(row)?, cents(row, "elsewhere_cents")?)),
        )
    }

    fn odd_lines(
        &self,
        merchant: &Id<Merchant>,
        since: Timestamp,
        most: u32,
    ) -> Result<Vec<OddLine>, DbFault> {
        // The kinds of the index `balance_lines_look`, so that only these are read.
        let sql = lines!(
            "l.kind IN ('paid_back_there','dispute','unknown') AND l.merchant_id = ? AND l.at >= ?
             ORDER BY l.at DESC, l.provider_ref DESC LIMIT ?"
        );
        let given = [merchant.as_str().into(), at(since), i64::from(most).into()];
        self.0.rows(sql, &given, |row| {
            Ok(OddLine {
                row: line(row)?,
                order: maybe_parsed(row, "order_id")?,
            })
        })
    }
}
