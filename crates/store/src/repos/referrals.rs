//! Clients who bring a friend.

use jiff::Timestamp;
use openmind_core::discount::DiscountCode;
use openmind_core::id::{CreditMove, Id, Order, Person, Studio};
use openmind_core::referral::ReferralState;
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::Saved;
use openmind_ports::repos::referrals::{
    Brought, DueReferral, ReferralOfferRow, ReferralRepo, ReferralRow, ReferralSums,
};

use super::SqlRepos;
use super::codes::{income, is_kept, is_sale};
use super::discounts::{off, off_values};
use crate::columns::{as_json, at, cents, chosen, first, number, parsed, saved, time, word};

fn offer(row: &dyn Row) -> Result<ReferralOfferRow, DbFault> {
    Ok(ReferralOfferRow {
        merchant: parsed(row, "merchant_id")?,
        is_on: row.int("is_on")? != 0,
        off: off(row)?,
        reward: cents(row, "reward_cents")?,
        version: number(row, "version")?,
    })
}

/// The visit is one at the same merchant, after the sale. It can be of someone the friend bought
/// for, such as a child.
const DUE: &str = "WITH open AS (
       SELECT r.order_id, r.merchant_id, r.referrer_id, r.friend_id, r.reward_cents, r.state,
         r.created_at, o.studio_id, o.state AS sale,
         EXISTS (
           SELECT 1 FROM bookings AS b JOIN sessions AS s USING (session_id)
             JOIN studios AS at USING (studio_id)
           WHERE b.state = 'attended' AND at.merchant_id = r.merchant_id
             AND s.ends_at > r.created_at AND s.ends_at <= ?1
             AND b.person_id IN (
               SELECT r.friend_id UNION SELECT l.for_person_id FROM order_lines AS l
               WHERE l.order_id = r.order_id AND l.for_person_id IS NOT NULL)) AS has_come
       FROM referrals AS r JOIN orders AS o USING (order_id)
         JOIN people AS p ON p.person_id = r.referrer_id AND p.state = 'active'
       WHERE r.state = 'waiting')
     SELECT * FROM open WHERE sale IN ('void', 'refunded')
       OR (has_come AND sale IN ('paid', 'part_refunded'))
     ORDER BY created_at, order_id LIMIT ?2";

fn referral(row: &dyn Row) -> Result<ReferralRow, DbFault> {
    Ok(ReferralRow {
        order: parsed(row, "order_id")?,
        merchant: parsed(row, "merchant_id")?,
        referrer: parsed(row, "referrer_id")?,
        friend: parsed(row, "friend_id")?,
        reward: cents(row, "reward_cents")?,
        state: chosen(row, "state")?,
        created_at: time(row, "created_at")?,
    })
}

fn due(row: &dyn Row) -> Result<DueReferral, DbFault> {
    Ok(DueReferral {
        row: referral(row)?,
        studio: parsed(row, "studio_id")?,
        sale: chosen(row, "sale")?,
        has_come: row.int("has_come")? != 0,
    })
}

const SUMS: &str = concat!(
    "WITH sold AS (
       SELECT r.merchant_id, r.state = 'rewarded' AS is_rewarded, r.reward_cents,
         o.discount_cents, ",
    is_kept!(),
    " AS is_kept, ",
    income!(),
    " AS income
       FROM referrals AS r JOIN orders AS o USING (order_id) WHERE ",
    is_sale!(),
    ")
     SELECT merchant_id, sum(is_kept) AS friends, sum(is_rewarded) AS rewarded,
       sum(income) AS income, sum(is_kept * discount_cents) AS given,
       sum(is_rewarded * reward_cents) AS rewards
     FROM sold GROUP BY merchant_id"
);

impl<S: Sql> ReferralRepo for SqlRepos<'_, S> {
    fn offers(&self) -> Result<Vec<ReferralOfferRow>, DbFault> {
        let sql = "SELECT merchant_id, is_on, kind, value, reward_cents, version
                   FROM referral_offers";
        self.0.rows(sql, &[], offer)
    }

    fn set_offer(&self, row: &ReferralOfferRow) -> Result<Saved, DbFault> {
        let [kind, value] = off_values(row.off);
        let changed = self.0.run(
            "INSERT INTO referral_offers (merchant_id, is_on, kind, value, reward_cents, version)
             SELECT ?1, ?2, ?3, ?4, ?5, 1
             WHERE ?6 = 0 OR EXISTS (SELECT 1 FROM referral_offers WHERE merchant_id = ?1)
             ON CONFLICT (merchant_id) DO UPDATE SET is_on = excluded.is_on, kind = excluded.kind,
               value = excluded.value, reward_cents = excluded.reward_cents, version = version + 1
             WHERE version = ?6",
            &[
                row.merchant.as_str().into(),
                i64::from(row.is_on).into(),
                kind,
                value,
                row.reward.get().into(),
                i64::from(row.version).into(),
            ],
        )?;
        Ok(saved(changed))
    }

    fn code_of(&self, person: &Id<Person>) -> Result<Option<DiscountCode>, DbFault> {
        let sql = "SELECT code FROM referral_codes WHERE person_id = ?";
        let given = [person.as_str().into()];
        Ok(first(self.0.rows(sql, &given, |row| parsed(row, "code"))?))
    }

    fn whose(&self, code: &DiscountCode) -> Result<Option<Id<Person>>, DbFault> {
        let sql = "SELECT coalesce(p.merged_into, p.person_id) AS person_id
                   FROM referral_codes JOIN people AS p USING (person_id) WHERE code = ?";
        let given = [code.as_str().into()];
        let found = self.0.rows(sql, &given, |row| parsed(row, "person_id"))?;
        Ok(first(found))
    }

    fn add_code(&self, code: &DiscountCode, person: &Id<Person>) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO referral_codes (code, person_id) VALUES (?, ?)",
            &[code.as_str().into(), person.as_str().into()],
        )?;
        Ok(())
    }

    fn share_address(&self, one: &Id<Person>, other: &Id<Person>) -> Result<bool, DbFault> {
        let found = self.0.rows(
            "SELECT 1 AS n FROM contact_points AS a JOIN contact_points AS b USING (kind, value)
             WHERE a.person_id = ? AND b.person_id = ? AND a.kind = 'email' LIMIT 1",
            &[one.as_str().into(), other.as_str().into()],
            |row| row.int("n"),
        )?;
        Ok(!found.is_empty())
    }

    fn has_begun(&self, friend: &Id<Person>) -> Result<bool, DbFault> {
        let found = self.0.rows(
            "SELECT 1 AS n FROM referrals AS r JOIN orders AS o USING (order_id)
             WHERE r.friend_id = ? AND o.state <> 'void' LIMIT 1",
            &[friend.as_str().into()],
            |row| row.int("n"),
        )?;
        Ok(!found.is_empty())
    }

    fn add(&self, row: &ReferralRow) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO referrals (order_id, merchant_id, referrer_id, friend_id, reward_cents,
               state, created_at) VALUES (?, ?, ?, ?, ?, ?, ?)",
            &[
                row.order.as_str().into(),
                row.merchant.as_str().into(),
                row.referrer.as_str().into(),
                row.friend.as_str().into(),
                row.reward.get().into(),
                word(&row.state)?,
                at(row.created_at),
            ],
        )?;
        Ok(())
    }

    fn of_order(&self, order: &Id<Order>) -> Result<Option<ReferralRow>, DbFault> {
        let sql = "SELECT order_id, merchant_id, referrer_id, friend_id, reward_cents, state,
                     created_at FROM referrals WHERE order_id = ?";
        Ok(first(self.0.rows(
            sql,
            &[order.as_str().into()],
            referral,
        )?))
    }

    fn wait_again(&self, order: &Id<Order>) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE referrals SET state = 'waiting' WHERE order_id = ? AND state = 'refused'",
            &[order.as_str().into()],
        )?;
        Ok(())
    }

    fn due(&self, came_by: Timestamp, most: u32) -> Result<Vec<DueReferral>, DbFault> {
        self.0
            .rows(DUE, &[at(came_by), i64::from(most).into()], due)
    }

    fn settle(
        &self,
        order: &Id<Order>,
        state: ReferralState,
        credit: Option<&Id<CreditMove>>,
    ) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE referrals SET state = ?, move_id = ? WHERE order_id = ?",
            &[
                word(&state)?,
                credit.map(Id::as_str).into(),
                order.as_str().into(),
            ],
        )?;
        Ok(())
    }

    fn brought_by(&self, referrer: &Id<Person>) -> Result<Vec<Brought>, DbFault> {
        self.0.rows(
            "SELECT r.merchant_id, sum(r.state = 'waiting' AND o.state <> 'refunded') AS waiting,
               sum(r.state = 'rewarded') AS rewarded,
               sum((r.state = 'rewarded') * r.reward_cents) AS rewards
             FROM referrals AS r JOIN orders AS o USING (order_id)
             WHERE r.referrer_id = ? AND r.state <> 'refused'
               AND o.state IN ('paid', 'part_refunded', 'refunded')
             GROUP BY r.merchant_id",
            &[referrer.as_str().into()],
            |row| {
                Ok(Brought {
                    merchant: parsed(row, "merchant_id")?,
                    waiting: number(row, "waiting")?,
                    rewarded: number(row, "rewarded")?,
                    rewards: cents(row, "rewards")?,
                })
            },
        )
    }

    fn sums(&self, studios: &[Id<Studio>]) -> Result<Vec<ReferralSums>, DbFault> {
        self.0.rows(SUMS, &[as_json(studios)?], |row| {
            Ok(ReferralSums {
                merchant: parsed(row, "merchant_id")?,
                friends: number(row, "friends")?,
                rewarded: number(row, "rewarded")?,
                income: cents(row, "income")?,
                given: cents(row, "given")?,
                rewards: cents(row, "rewards")?,
            })
        })
    }
}
