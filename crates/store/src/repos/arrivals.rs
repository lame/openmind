//! Who came from which marketing plan.

use jiff::{SignedDuration, Timestamp};
use openmind_core::id::{Id, MarketingPlan, Person, Studio};
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::arrivals::{ArrivalRepo, Origin, SoldRow, SourceRow};

use super::SqlRepos;
use super::codes::{income, is_first, is_kept, is_sale};
use crate::columns::{as_json, at, cents, first, number, parsed};

const RESULT: &str = "
WITH counted (source, medium, visits, sign_ups, bookings) AS (
  SELECT source, medium, clicks, 0, 0 FROM short_links WHERE plan_id = ?1
  UNION ALL
  SELECT source, medium, 0, is_new, 0 FROM plan_arrivals WHERE plan_id = ?1
  UNION ALL
  SELECT came.source, came.medium, 0, 0, 1
  FROM plan_arrivals AS came
  JOIN bookings AS b ON b.booked_by = came.person_id
    AND b.created_at BETWEEN came.arrived_at AND came.arrived_at + ?2
  WHERE came.plan_id = ?1 AND b.source = 'client'
    AND b.state IN ('booked', 'attended', 'no_show')
    AND NOT EXISTS (
      SELECT 1 FROM plan_arrivals AS later
      WHERE later.person_id = came.person_id
        AND later.arrived_at > came.arrived_at AND later.arrived_at <= b.created_at)
)
SELECT source, medium, sum(visits) AS visits, sum(sign_ups) AS sign_ups, sum(bookings) AS bookings
FROM counted GROUP BY source, medium
ORDER BY bookings DESC, sign_ups DESC, visits DESC, source, medium";

const SOLD: &str = concat!(
    "WITH sold AS (
       SELECT o.buyer_id, o.currency, ",
    is_kept!(),
    " AS is_kept, ",
    is_first!(),
    " AS is_first, ",
    income!(),
    " AS income,
         (SELECT c.plan_id FROM discount_uses AS u JOIN plan_codes AS c USING (discount_id)
          WHERE u.order_id = o.order_id) AS code_plan,
         (SELECT max(arrived_at) FROM plan_arrivals AS came
          WHERE came.person_id = o.buyer_id
            AND came.arrived_at BETWEEN o.created_at - ?3 AND o.created_at) AS came_at
       FROM orders AS o WHERE ",
    is_sale!(),
    " AND o.order_id IN (
         SELECT order_id FROM orders
         WHERE buyer_id IN (SELECT person_id FROM plan_arrivals WHERE plan_id = ?2)
         UNION
         SELECT order_id FROM plan_codes JOIN discount_uses USING (discount_id)
         WHERE plan_id = ?2))
     SELECT coalesce(came.source, 'code') AS source, coalesce(came.medium, 'code') AS medium,
       sold.currency, sum(sold.is_kept) AS sales, sum(sold.is_first) AS new_clients,
       sum(sold.income) AS income
     FROM sold LEFT JOIN plan_arrivals AS came
       ON came.person_id = sold.buyer_id AND came.arrived_at = sold.came_at AND came.plan_id = ?2
     WHERE coalesce(sold.code_plan, came.plan_id) = ?2
     GROUP BY 1, 2, 3 ORDER BY income DESC, 1, 2, 3"
);

fn sold(row: &dyn Row) -> Result<SoldRow, DbFault> {
    Ok(SoldRow {
        source: parsed(row, "source")?,
        medium: parsed(row, "medium")?,
        currency: parsed(row, "currency")?,
        sales: number(row, "sales")?,
        new_clients: number(row, "new_clients")?,
        income: cents(row, "income")?,
    })
}

fn origin(row: &dyn Row) -> Result<Origin, DbFault> {
    Ok(Origin {
        plan: parsed(row, "plan_id")?,
        source: parsed(row, "source")?,
        medium: parsed(row, "medium")?,
    })
}

fn source(row: &dyn Row) -> Result<SourceRow, DbFault> {
    Ok(SourceRow {
        source: parsed(row, "source")?,
        medium: parsed(row, "medium")?,
        visits: number(row, "visits")?,
        sign_ups: number(row, "sign_ups")?,
        bookings: number(row, "bookings")?,
    })
}

impl<S: Sql> ArrivalRepo for SqlRepos<'_, S> {
    fn plan_of_tag(&self, tag: &str) -> Result<Option<Id<MarketingPlan>>, DbFault> {
        let found = self.0.rows(
            "SELECT plan_id FROM marketing_plans WHERE tag = ?",
            &[tag.into()],
            |row| parsed(row, "plan_id"),
        )?;
        Ok(first(found))
    }

    fn since(&self, person: &Id<Person>, since: Timestamp) -> Result<Vec<Origin>, DbFault> {
        self.0.rows(
            "SELECT plan_id, source, medium FROM plan_arrivals
             WHERE person_id = ? AND arrived_at > ? ORDER BY arrived_at DESC",
            &[person.as_str().into(), at(since)],
            origin,
        )
    }

    fn add(
        &self,
        person: &Id<Person>,
        origin: &Origin,
        now: Timestamp,
        new_since: Timestamp,
    ) -> Result<(), DbFault> {
        self.0.run(
            "INSERT OR IGNORE INTO plan_arrivals
               (person_id, arrived_at, plan_id, source, medium, is_new)
             SELECT person_id, ?, ?, ?, ?, created_at >= ? AND NOT EXISTS (
                 SELECT 1 FROM plan_arrivals AS other
                 WHERE other.person_id = people.person_id)
             FROM people WHERE person_id = ?",
            &[
                at(now),
                origin.plan.as_str().into(),
                origin.source.as_str().into(),
                origin.medium.as_str().into(),
                at(new_since),
                person.as_str().into(),
            ],
        )?;
        Ok(())
    }

    fn forget_before(&self, limit: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "DELETE FROM plan_arrivals WHERE arrived_at < ?",
            &[at(limit)],
        )?;
        Ok(())
    }

    fn result(
        &self,
        plan: &Id<MarketingPlan>,
        within: SignedDuration,
    ) -> Result<Vec<SourceRow>, DbFault> {
        let within = i64::try_from(within.as_millis()).unwrap_or(i64::MAX);
        self.0
            .rows(RESULT, &[plan.as_str().into(), within.into()], source)
    }

    fn sold(
        &self,
        plan: &Id<MarketingPlan>,
        within: SignedDuration,
        studios: &[Id<Studio>],
    ) -> Result<Vec<SoldRow>, DbFault> {
        let within = i64::try_from(within.as_millis()).unwrap_or(i64::MAX);
        let given = [as_json(studios)?, plan.as_str().into(), within.into()];
        self.0.rows(SOLD, &given, sold)
    }
}
