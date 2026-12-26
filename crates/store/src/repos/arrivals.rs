//! Who came from which marketing plan.

use jiff::{SignedDuration, Timestamp};
use openmind_core::id::{Id, MarketingPlan, Person};
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::arrivals::{ArrivalRepo, Origin, SourceRow};

use super::SqlRepos;
use crate::columns::{at, first, number, parsed};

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
}
