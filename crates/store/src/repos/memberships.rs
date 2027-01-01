//! Memberships, their periods and their freezes.

use std::num::NonZeroU8;

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::id::{Id, Membership, Merchant, OrderLine, Person, Product};
use openmind_core::level::HeldLevel;
use openmind_core::membership::Days;
use openmind_ports::database::{DbFault, Row, Sql, SqlValue};
use openmind_ports::repos::Saved;
use openmind_ports::repos::memberships::{
    Bill, FreezeRow, MembershipRepo, MembershipRow, PeriodPass, PeriodRow,
};

use super::SqlRepos;
use crate::columns::{
    as_json, at, cents, chosen, first, json, maybe_at, maybe_parsed, maybe_time, number, parsed,
    saved, time, word,
};

macro_rules! memberships {
    ($rest:literal) => {
        concat!("SELECT m.* FROM memberships AS m ", $rest)
    };
}

macro_rules! periods {
    ($rest:literal) => {
        concat!(
            "SELECT p.*, l.order_id FROM billing_periods AS p
             LEFT JOIN order_lines AS l USING (order_line_id) ",
            $rest
        )
    };
}

fn day(day: Date) -> SqlValue {
    SqlValue::Text(day.to_string())
}

fn maybe_day(day: Option<Date>) -> SqlValue {
    day.map(|day| day.to_string()).as_deref().into()
}

fn membership(row: &dyn Row) -> Result<MembershipRow, DbFault> {
    Ok(MembershipRow {
        id: parsed(row, "membership_id")?,
        person: parsed(row, "person_id")?,
        payer: parsed(row, "payer_id")?,
        product: parsed(row, "product_id")?,
        merchant: parsed(row, "merchant_id")?,
        studio: parsed(row, "studio_id")?,
        state: chosen(row, "state")?,
        agreement: json(row, "terms_json")?,
        anchor: NonZeroU8::new(number(row, "anchor_day")?).ok_or(DbFault::Corrupt {
            column: "anchor_day",
        })?,
        started_on: parsed(row, "started_on")?,
        next_bill_on: parsed(row, "next_bill_on")?,
        committed_until: maybe_parsed(row, "committed_until_on")?,
        not_before: maybe_parsed(row, "not_before_on")?,
        end_on: maybe_parsed(row, "end_on")?,
        hold: row
            .maybe_text("billing_hold")?
            .map(|_| chosen(row, "billing_hold"))
            .transpose()?,
        created_at: time(row, "created_at")?,
        version: number(row, "version")?,
    })
}

fn period(row: &dyn Row) -> Result<PeriodRow, DbFault> {
    Ok(PeriodRow {
        membership: parsed(row, "membership_id")?,
        days: Days {
            from: parsed(row, "period_from_on")?,
            until: parsed(row, "period_until_on")?,
        },
        number: number(row, "number")?,
        amount: cents(row, "amount_cents")?,
        earned: cents(row, "earned_cents")?,
        earned_until: maybe_parsed(row, "earned_until_on")?,
        bill: maybe_parsed(row, "order_id")?
            .zip(maybe_parsed(row, "order_line_id")?)
            .map(|(order, line)| Bill { order, line }),
        state: chosen(row, "state")?,
        tries: number(row, "attempt")?,
        next_try_at: maybe_time(row, "next_try_at")?,
    })
}

impl<S: Sql> MembershipRepo for SqlRepos<'_, S> {
    fn add(&self, new: &MembershipRow) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO memberships (membership_id, person_id, payer_id, product_id, merchant_id,
               studio_id, state, terms_json, anchor_day, started_on, next_bill_on,
               committed_until_on, not_before_on, end_on, billing_hold, created_at, version)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                new.id.as_str().into(),
                new.person.as_str().into(),
                new.payer.as_str().into(),
                new.product.as_str().into(),
                new.merchant.as_str().into(),
                new.studio.as_str().into(),
                word(&new.state)?,
                as_json(&new.agreement)?,
                i64::from(new.anchor.get()).into(),
                day(new.started_on),
                day(new.next_bill_on),
                maybe_day(new.committed_until),
                maybe_day(new.not_before),
                maybe_day(new.end_on),
                new.hold.as_ref().map_or(Ok(SqlValue::Null), word)?,
                at(new.created_at),
                i64::from(new.version).into(),
            ],
        )?;
        Ok(())
    }

    fn get(&self, id: &Id<Membership>) -> Result<Option<MembershipRow>, DbFault> {
        let sql = memberships!("WHERE membership_id = ?");
        let found = self.0.rows(sql, &[id.as_str().into()], membership)?;
        Ok(first(found))
    }

    fn change(&self, row: &MembershipRow) -> Result<Saved, DbFault> {
        let changed = self.0.run(
            "UPDATE memberships SET state = ?, anchor_day = ?, next_bill_on = ?, end_on = ?,
               committed_until_on = ?, billing_hold = ?, version = version + 1
             WHERE membership_id = ? AND version = ?",
            &[
                word(&row.state)?,
                i64::from(row.anchor.get()).into(),
                day(row.next_bill_on),
                maybe_day(row.end_on),
                maybe_day(row.committed_until),
                row.hold.as_ref().map_or(Ok(SqlValue::Null), word)?,
                row.id.as_str().into(),
                i64::from(row.version).into(),
            ],
        )?;
        Ok(saved(changed))
    }

    fn of(&self, person: &Id<Person>) -> Result<Vec<MembershipRow>, DbFault> {
        self.0.rows(
            memberships!(
                "WHERE person_id = ?1 OR payer_id = ?1 ORDER BY created_at DESC, membership_id DESC"
            ),
            &[person.as_str().into()],
            membership,
        )
    }

    fn has(&self, person: &Id<Person>, product: &Id<Product>) -> Result<bool, DbFault> {
        let found = self.0.rows(
            "SELECT 1 AS n FROM memberships
             WHERE product_id = ? AND person_id = ? AND state <> 'ended' LIMIT 1",
            &[product.as_str().into(), person.as_str().into()],
            |row| row.int("n"),
        )?;
        Ok(!found.is_empty())
    }

    fn levels_of(&self, person: &Id<Person>) -> Result<Vec<HeldLevel>, DbFault> {
        self.0.rows(
            "SELECT client_level_id, l.name, l.rank, date(m.end_on, '-1 day') AS last_day
             FROM memberships AS m JOIN products USING (product_id)
             JOIN client_levels AS l USING (client_level_id)
             WHERE person_id = ? AND m.state IN ('active', 'frozen', 'ending')
               AND l.archived_at IS NULL",
            &[person.as_str().into()],
            |row| {
                Ok(HeldLevel {
                    level: parsed(row, "client_level_id")?,
                    name: row.text("name")?,
                    rank: number(row, "rank")?,
                    last_day: maybe_parsed(row, "last_day")?,
                })
            },
        )
    }

    fn due(
        &self,
        merchant: &Id<Merchant>,
        today: Date,
        most: u32,
    ) -> Result<Vec<Id<Membership>>, DbFault> {
        self.0.rows(
            "SELECT membership_id FROM memberships
             WHERE merchant_id = ?1 AND state IN ('active', 'ending') AND next_bill_on <= ?2
               AND billing_hold IS NULL AND (end_on IS NULL OR next_bill_on < end_on)
             UNION ALL SELECT membership_id FROM memberships
             WHERE merchant_id = ?1 AND state = 'ending' AND end_on <= ?2
             UNION ALL SELECT membership_id FROM membership_freezes AS f
               JOIN memberships AS m USING (membership_id)
             WHERE f.state = 'planned' AND from_on <= ?2 AND merchant_id = ?1
             UNION ALL SELECT membership_id FROM membership_freezes AS f
               JOIN memberships AS m USING (membership_id)
             WHERE f.state = 'running' AND until_on <= ?2 AND merchant_id = ?1
             LIMIT ?3",
            &[merchant.as_str().into(), day(today), i64::from(most).into()],
            |row| parsed(row, "membership_id"),
        )
    }

    fn add_period(&self, new: &PeriodRow) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO billing_periods (membership_id, period_from_on, period_until_on, number,
               amount_cents, earned_cents, earned_until_on, order_line_id, state, attempt, next_try_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                new.membership.as_str().into(),
                day(new.days.from),
                day(new.days.until),
                i64::from(new.number).into(),
                new.amount.get().into(),
                new.earned.get().into(),
                maybe_day(new.earned_until),
                new.bill.as_ref().map(|bill| bill.line.as_str()).into(),
                word(&new.state)?,
                i64::from(new.tries).into(),
                maybe_at(new.next_try_at),
            ],
        )?;
        Ok(())
    }

    fn change_period(&self, row: &PeriodRow) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE billing_periods SET amount_cents = ?, earned_cents = ?, earned_until_on = ?,
               state = ?, attempt = ?, next_try_at = ?
             WHERE membership_id = ? AND period_from_on = ?",
            &[
                row.amount.get().into(),
                row.earned.get().into(),
                maybe_day(row.earned_until),
                word(&row.state)?,
                i64::from(row.tries).into(),
                maybe_at(row.next_try_at),
                row.membership.as_str().into(),
                day(row.days.from),
            ],
        )?;
        Ok(())
    }

    fn period_of(&self, line: &Id<OrderLine>) -> Result<Option<PeriodRow>, DbFault> {
        let sql = periods!("WHERE p.order_line_id = ?");
        Ok(first(self.0.rows(sql, &[line.as_str().into()], period)?))
    }

    fn periods(&self, id: &Id<Membership>) -> Result<Vec<PeriodRow>, DbFault> {
        let sql = periods!("WHERE membership_id = ? ORDER BY period_from_on DESC");
        self.0.rows(sql, &[id.as_str().into()], period)
    }

    fn unpaid(
        &self,
        merchant: &Id<Merchant>,
        now: Timestamp,
        most: u32,
    ) -> Result<Vec<Id<Membership>>, DbFault> {
        self.0.rows(
            "SELECT membership_id FROM memberships
             WHERE merchant_id = ?2 AND membership_id IN (
                 SELECT membership_id FROM billing_periods
                 WHERE state IN ('due', 'retrying') AND next_try_at <= ?1)
               AND (billing_hold IS NULL OR membership_id IN (
                 SELECT membership_id FROM billing_periods
                 WHERE state IN ('due', 'retrying') AND state = 'due' AND next_try_at <= ?1))
             LIMIT ?3",
            &[at(now), merchant.as_str().into(), i64::from(most).into()],
            |row| parsed(row, "membership_id"),
        )
    }

    fn hold(&self, id: &Id<Membership>) -> Result<bool, DbFault> {
        let changed = self.0.run(
            "UPDATE memberships SET billing_hold = 'staff', version = version + 1
             WHERE membership_id = ? AND billing_hold IS NULL",
            &[id.as_str().into()],
        )?;
        Ok(changed > 0)
    }

    fn has_place(&self, id: &Id<Membership>, days: Days) -> Result<bool, DbFault> {
        let found = self.0.rows(
            "SELECT 1 AS n FROM entitlements AS e
             JOIN entitlement_uses AS u USING (entitlement_id)
             JOIN bookings AS b USING (booking_id) JOIN sessions AS s USING (session_id)
             WHERE e.source = 'membership' AND e.source_id > ?1 || '/' AND e.source_id < ?1 || '0'
               AND s.local_on >= ?2 AND s.local_on < ?3
               AND b.state IN ('held', 'offered', 'booked', 'attended')
             GROUP BY booking_id HAVING sum(u.uses) > 0 LIMIT 1",
            &[id.as_str().into(), day(days.from), day(days.until)],
            |row| row.int("n"),
        )?;
        Ok(!found.is_empty())
    }

    fn unearned(
        &self,
        merchant: &Id<Merchant>,
        today: Date,
        most: u32,
    ) -> Result<Vec<PeriodRow>, DbFault> {
        self.0.rows(
            periods!(
                "JOIN memberships AS m USING (membership_id)
                 WHERE earned_cents < amount_cents AND earned_until_on < ? AND merchant_id = ?
                 ORDER BY earned_until_on LIMIT ?"
            ),
            &[day(today), merchant.as_str().into(), i64::from(most).into()],
            period,
        )
    }

    fn passes(&self, id: &Id<Membership>) -> Result<Vec<PeriodPass>, DbFault> {
        // Every source of it begins with its id and a slash, and "0" is the next letter.
        self.0.rows(
            "SELECT entitlement_id, substr(source_id, length(?1) + 2) AS number FROM entitlements
             WHERE source = 'membership' AND source_id > ?1 || '/' AND source_id < ?1 || '0'",
            &[id.as_str().into()],
            |row| Ok((parsed(row, "entitlement_id")?, parsed(row, "number")?)),
        )
    }

    fn freezes(&self, id: &Id<Membership>) -> Result<Vec<FreezeRow>, DbFault> {
        self.0.rows(
            "SELECT from_on, until_on, state FROM membership_freezes
             WHERE membership_id = ? ORDER BY from_on",
            &[id.as_str().into()],
            |row| {
                Ok(FreezeRow {
                    days: Days {
                        from: parsed(row, "from_on")?,
                        until: parsed(row, "until_on")?,
                    },
                    state: chosen(row, "state")?,
                })
            },
        )
    }

    fn put_freeze(&self, id: &Id<Membership>, freeze: &FreezeRow) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO membership_freezes (membership_id, from_on, until_on, state)
             VALUES (?, ?, ?, ?)
             ON CONFLICT (membership_id, from_on)
             DO UPDATE SET until_on = excluded.until_on, state = excluded.state",
            &[
                id.as_str().into(),
                day(freeze.days.from),
                day(freeze.days.until),
                word(&freeze.state)?,
            ],
        )?;
        Ok(())
    }

    fn drop_freeze(&self, id: &Id<Membership>, from: Date) -> Result<(), DbFault> {
        self.0.run(
            "DELETE FROM membership_freezes WHERE membership_id = ? AND from_on = ?",
            &[id.as_str().into(), day(from)],
        )?;
        Ok(())
    }
}
