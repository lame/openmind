//! Discount codes in marketing: their plans, and what sales with them came to.

use openmind_core::id::{Discount, Id, MarketingPlan, Merchant, Studio};
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::codes::{CodeInPlan, CodeRepo, CodeSales};

use super::SqlRepos;
use crate::columns::{as_json, cents, number, parsed};

/// What a sale `o` is for marketing, in the studios of `?1`. A bill of a membership is no sale of its
/// own, and what came from another system was sold there.
macro_rules! is_sale {
    () => {
        "o.state IN ('paid', 'part_refunded', 'refunded')
         AND o.channel NOT IN ('billing', 'import')
         AND o.studio_id IN (SELECT value FROM json_each(?1))"
    };
}

/// Whether the sale `o` was not given back in full.
macro_rules! is_kept {
    () => {
        "(o.state <> 'refunded')"
    };
}

/// Whether the buyer of the sale `o` had never bought anything before, here or in another system.
macro_rules! is_first {
    () => {
        "(o.state <> 'refunded' AND o.buyer_id IS NOT NULL
          AND NOT EXISTS (
            SELECT 1 FROM orders AS earlier
            WHERE earlier.buyer_id = o.buyer_id AND earlier.state IN ('paid', 'part_refunded')
              AND (earlier.paid_at, earlier.number) < (o.paid_at, o.number))
          AND NOT EXISTS (
            SELECT 1 FROM entitlements AS brought
            WHERE brought.person_id = o.buyer_id AND brought.source = 'import')
          AND NOT EXISTS (
            SELECT 1 FROM bookings AS came
            WHERE came.person_id = o.buyer_id AND came.source = 'import'
              AND came.state = 'attended'))"
    };
}

/// What the sale `o` brought in and left there: without tax, tips, what went back other than as
/// credit, and the share that was paid with credit or a gift card, because that came in before.
///
/// The share is `paid * goods / total`, rounded half up. The product of two large amounts would not
/// fit, and SQLite would go on with a fraction. So what was paid is multiplied in two pieces.
/// That is exact for sales of up to ten thousand million (10^12 cents), far above any here.
macro_rules! income {
    () => {
        "max(0, (o.total_cents - o.tax_cents - o.tip_cents)
          - coalesce((SELECT high * goods / total * 1000000
                + (2 * (high * goods % total * 1000000 + low * goods) + total) / (2 * total)
              FROM (SELECT sum(p.amount_cents) / 1000000 AS high,
                  sum(p.amount_cents) % 1000000 AS low, nullif(o.total_cents, 0) AS total,
                  o.total_cents - o.tax_cents - o.tip_cents AS goods
                FROM payments AS p WHERE p.order_id = o.order_id AND p.state = 'succeeded'
                  AND p.tender IN ('credit', 'gift_card'))), 0)
          - coalesce((SELECT sum(t.unearned_cents + t.earned_cents)
              FROM payments AS p JOIN refunds AS r USING (payment_id)
              JOIN refund_parts AS t USING (refund_id)
              WHERE p.order_id = o.order_id AND r.state <> 'failed' AND r.destination <> 'credit'
                AND p.tender NOT IN ('credit', 'gift_card')
                AND t.order_line_id IS NOT NULL), 0))"
    };
}
pub(super) use {income, is_first, is_kept, is_sale};

const SALES: &str = concat!(
    "WITH sold AS (
       SELECT u.discount_id, o.currency, ",
    is_kept!(),
    " AS is_kept, u.amount_cents AS given, ",
    is_first!(),
    " AS is_first, ",
    income!(),
    " AS income
       FROM discount_uses AS u JOIN orders AS o USING (order_id) WHERE ",
    is_sale!(),
    ")
     SELECT discount_id, currency, sum(is_kept) AS sales, sum(is_first) AS new_clients,
       sum(income) AS income, sum(is_kept * given) AS given
     FROM sold GROUP BY discount_id, currency"
);

fn code(row: &dyn Row) -> Result<CodeSales, DbFault> {
    Ok(CodeSales {
        discount: parsed(row, "discount_id")?,
        currency: parsed(row, "currency")?,
        sales: number(row, "sales")?,
        new_clients: number(row, "new_clients")?,
        income: cents(row, "income")?,
        given: cents(row, "given")?,
    })
}

impl<S: Sql> CodeRepo for SqlRepos<'_, S> {
    fn sellers(&self, studios: &[Id<Studio>]) -> Result<Vec<Id<Merchant>>, DbFault> {
        self.0.rows(
            "SELECT DISTINCT merchant_id FROM studios
             WHERE studio_id IN (SELECT value FROM json_each(?))",
            &[as_json(studios)?],
            |row| parsed(row, "merchant_id"),
        )
    }

    fn sales(&self, studios: &[Id<Studio>]) -> Result<Vec<CodeSales>, DbFault> {
        self.0.rows(SALES, &[as_json(studios)?], code)
    }

    fn plans(&self) -> Result<Vec<CodeInPlan>, DbFault> {
        let sql = "SELECT discount_id, plan_id FROM plan_codes";
        self.0.rows(sql, &[], |row| {
            Ok((parsed(row, "discount_id")?, parsed(row, "plan_id")?))
        })
    }

    fn set_plan(
        &self,
        discount: &Id<Discount>,
        plan: Option<&Id<MarketingPlan>>,
    ) -> Result<(), DbFault> {
        self.0.run(
            "DELETE FROM plan_codes WHERE discount_id = ?",
            &[discount.as_str().into()],
        )?;
        if let Some(plan) = plan {
            self.0.run(
                "INSERT INTO plan_codes (discount_id, plan_id) VALUES (?, ?)",
                &[discount.as_str().into(), plan.as_str().into()],
            )?;
        }
        Ok(())
    }
}
