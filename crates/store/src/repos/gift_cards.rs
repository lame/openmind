//! Gift cards that were sold.

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::gift_card::GiftCardState;
use openmind_core::id::{GiftCard, Id, Merchant, OrderLine, Person};
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::gift_cards::{GiftCardRepo, GiftCardRow, GiftCardSale};

use super::SqlRepos;
use super::back_there::paid_back_there;
use crate::columns::{at, cents, chosen, first, maybe_at, maybe_parsed, parsed, word};

macro_rules! cards {
    ($rest:literal) => {
        concat!(
            "SELECT gift_card_id, merchant_id, order_line_id, code_hash, code_sealed, amount_cents,
               last_day, state FROM gift_cards ",
            $rest
        )
    };
}

fn card(row: &dyn Row) -> Result<GiftCardRow, DbFault> {
    Ok(GiftCardRow {
        id: parsed(row, "gift_card_id")?,
        merchant: parsed(row, "merchant_id")?,
        line: maybe_parsed(row, "order_line_id")?,
        code_hash: row.text("code_hash")?,
        code_sealed: row.text("code_sealed")?,
        amount: cents(row, "amount_cents")?,
        last_day: maybe_parsed(row, "last_day")?,
        state: chosen(row, "state")?,
    })
}

impl<S: Sql> GiftCardRepo for SqlRepos<'_, S> {
    fn add(&self, row: &GiftCardRow, now: Timestamp) -> Result<(), DbFault> {
        let last_day = row.last_day.map(|day| day.to_string());
        self.0.run(
            "INSERT INTO gift_cards (gift_card_id, merchant_id, order_line_id, code_hash,
               code_sealed, amount_cents, last_day, state, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                row.id.as_str().into(),
                row.merchant.as_str().into(),
                row.line.as_ref().map(Id::as_str).into(),
                row.code_hash.as_str().into(),
                row.code_sealed.as_str().into(),
                row.amount.get().into(),
                last_day.as_deref().into(),
                word(&row.state)?,
                at(now),
            ],
        )?;
        Ok(())
    }

    fn get(&self, id: &Id<GiftCard>) -> Result<Option<GiftCardRow>, DbFault> {
        let sql = cards!("WHERE gift_card_id = ?");
        Ok(first(self.0.rows(sql, &[id.as_str().into()], card)?))
    }

    fn by_code(&self, code_hash: &str) -> Result<Option<GiftCardRow>, DbFault> {
        let sql = cards!("WHERE code_hash = ?");
        Ok(first(self.0.rows(sql, &[code_hash.into()], card)?))
    }

    fn of_line(&self, line: &Id<OrderLine>) -> Result<Option<GiftCardRow>, DbFault> {
        let sql = cards!("WHERE order_line_id = ?");
        Ok(first(self.0.rows(sql, &[line.as_str().into()], card)?))
    }

    fn sale_of(&self, id: &Id<GiftCard>) -> Result<Option<GiftCardSale>, DbFault> {
        let found = self.0.rows(
            "SELECT o.buyer_id, o.studio_id, o.channel FROM gift_cards AS g
             JOIN order_lines AS l USING (order_line_id) JOIN orders AS o USING (order_id)
             WHERE g.gift_card_id = ?",
            &[id.as_str().into()],
            |row| {
                Ok(GiftCardSale {
                    buyer: maybe_parsed(row, "buyer_id")?,
                    studio: parsed(row, "studio_id")?,
                    through: chosen(row, "channel")?,
                })
            },
        )?;
        Ok(first(found))
    }

    fn is_stopped(&self, id: &Id<GiftCard>) -> Result<bool, DbFault> {
        let found = self.0.rows(
            concat!(
                "WITH paid AS (
                   SELECT p.order_id, p.amount_cents, ",
                paid_back_there!("p"),
                " AS there_cents,
                     (SELECT coalesce(sum(r.amount_cents), 0) FROM refunds AS r
                      WHERE r.payment_id = p.payment_id AND r.state <> 'failed') AS refunded_cents
                   FROM gift_cards JOIN order_lines USING (order_line_id)
                     JOIN payments AS p USING (order_id)
                   WHERE gift_card_id = ?1 AND p.state = 'succeeded')
                 SELECT CASE WHEN EXISTS (SELECT 1 FROM paid JOIN stopped_payments USING (order_id))
                   OR (sum(there_cents) > 0 AND sum(CASE
                     WHEN amount_cents > refunded_cents + there_cents THEN 1 ELSE 0 END) = 0)
                   THEN 1 ELSE 0 END AS stopped
                 FROM paid"
            ),
            &[id.as_str().into()],
            |row| row.int("stopped"),
        )?;
        Ok(first(found) == Some(1))
    }

    fn set_state(
        &self,
        id: &Id<GiftCard>,
        state: GiftCardState,
        by: Option<&Id<Person>>,
        now: Timestamp,
    ) -> Result<(), DbFault> {
        let closed = (state != GiftCardState::Active).then_some(now);
        self.0.run(
            "UPDATE gift_cards SET state = ?, used_by_person_id = ?, closed_at = ?
             WHERE gift_card_id = ?",
            &[
                word(&state)?,
                by.map(Id::as_str).into(),
                maybe_at(closed),
                id.as_str().into(),
            ],
        )?;
        Ok(())
    }

    fn over(
        &self,
        merchant: &Id<Merchant>,
        today: Date,
        most: u32,
    ) -> Result<Vec<GiftCardRow>, DbFault> {
        let sql = cards!(
            "WHERE state = 'active' AND merchant_id = ? AND last_day < ?
             ORDER BY last_day LIMIT ?"
        );
        let today = today.to_string();
        let given = [
            merchant.as_str().into(),
            today.as_str().into(),
            i64::from(most).into(),
        ];
        self.0.rows(sql, &given, card)
    }
}
