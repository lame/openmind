//! What people have a right to, and what they used of it.

use std::collections::BTreeMap;
use std::num::NonZeroU16;
use std::slice;

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::id::{Booking, Id, Pass, PassUse, Person};
use openmind_core::membership::Days;
use openmind_core::money::Cents;
use openmind_core::pass::{PassFacts, PassState, UsedDays, UsesLeft, Window};
use openmind_core::product::{Coverage, Lasts, ProductTerms};
use openmind_ports::database::{DbFault, Row, Sql, SqlValue};
use openmind_ports::repos::passes::{HeldUse, NamedPass, NewPass, PassRepo, UseRow};
use serde::Deserialize;

use super::SqlRepos;
use crate::columns::{as_json, at, chosen, first, json, maybe_parsed, number, parsed, time, word};

/// A pass is only held by bookings that did not give it back, so only their days count.
macro_rules! passes {
    ($rest:literal) => {
        concat!(
            "SELECT e.entitlement_id, e.person_id, e.merchant_id, e.product_id, e.source, e.state, e.uses_granted,
               e.value_cents, e.starts_on, e.expires_on, e.created_at, p.terms_json, p.copy_json,
               (SELECT coalesce(sum(u.uses), 0) FROM entitlement_uses AS u
                WHERE u.entitlement_id = e.entitlement_id) AS used,
               (SELECT coalesce(sum(u.value_cents), 0) FROM entitlement_uses AS u
                WHERE u.entitlement_id = e.entitlement_id) AS value_used,
               (SELECT min(s.local_on) FROM bookings AS b JOIN sessions AS s USING (session_id)
                WHERE b.booking_id IN (SELECT booking_id FROM entitlement_uses AS u
                  WHERE u.entitlement_id = e.entitlement_id
                  GROUP BY booking_id HAVING sum(u.uses) > 0)) AS first_used,
               (SELECT max(s.local_on) FROM bookings AS b JOIN sessions AS s USING (session_id)
                WHERE b.booking_id IN (SELECT booking_id FROM entitlement_uses AS u
                  WHERE u.entitlement_id = e.entitlement_id
                  GROUP BY booking_id HAVING sum(u.uses) > 0)) AS last_used,
               EXISTS (SELECT 1 FROM followed WHERE our_id = iif(e.source = 'membership',
                 substr(e.source_id, 1, instr(e.source_id, '/') - 1), e.entitlement_id)) AS followed,
               f.from_on AS away_from, f.until_on AS away_until,
               EXISTS (SELECT 1 FROM stopped_payments JOIN order_lines AS l USING (order_id)
                 WHERE l.order_line_id IN (SELECT e.source_id WHERE e.source = 'order'
                   UNION ALL SELECT b.order_line_id FROM billing_periods AS b
                   WHERE e.source = 'membership' AND b.membership_id || '/' || b.number = e.source_id
                     AND b.membership_id = substr(e.source_id, 1, instr(e.source_id, '/') - 1)))
                 AS stopped
             FROM entitlements AS e JOIN products AS p USING (product_id)
             LEFT JOIN membership_freezes AS f ON e.source = 'membership' AND f.state <> 'over'
               AND f.membership_id = substr(e.source_id, 1, instr(e.source_id, '/') - 1) ",
            $rest
        )
    };
}

fn maybe_day(day: Option<Date>) -> SqlValue {
    day.map(|day| day.to_string()).as_deref().into()
}

/// The part of a product's text that a pass needs.
#[derive(Deserialize)]
struct Copy {
    name: String,
}

fn cents(row: &dyn Row, column: &'static str) -> Result<Cents, DbFault> {
    Cents::new(row.int(column)?).map_err(|_| DbFault::Corrupt { column })
}

/// How long it is good for, once it is used.
pub(super) fn lasts(terms: &ProductTerms) -> Lasts {
    match terms {
        ProductTerms::DropIn { valid } | ProductTerms::Pack { valid, .. } => valid.lasts,
        ProductTerms::Membership(_)
        | ProductTerms::Course { .. }
        | ProductTerms::GiftCard(_)
        | ProductTerms::Retail
        | ProductTerms::Fee
        | ProductTerms::Rental { .. } => Lasts::Forever,
    }
}

fn window(row: &dyn Row, terms: &ProductTerms) -> Result<Window, DbFault> {
    let from: Option<Date> = maybe_parsed(row, "starts_on")?;
    if let Some(from) = from {
        let until = maybe_parsed(row, "expires_on")?;
        return Ok(Window::Fixed { from, until });
    }
    let first = maybe_parsed(row, "first_used")?;
    let last = maybe_parsed(row, "last_used")?;
    Ok(Window::FromFirstUse {
        lasts: lasts(terms),
        used: first
            .zip(last)
            .map(|(first, last)| UsedDays { first, last }),
    })
}

fn pass(row: &dyn Row) -> Result<NamedPass, DbFault> {
    let terms: ProductTerms = json(row, "terms_json")?;
    let copy: BTreeMap<String, Copy> = json(row, "copy_json")?;
    let granted = row.maybe_int("uses_granted")?.map(u32::try_from);
    let granted = granted.transpose().map_err(|_| DbFault::Corrupt {
        column: "uses_granted",
    })?;
    let used: i64 = row.int("used")?;
    let left = granted.map_or(UsesLeft::Unlimited, |granted| {
        let left = i64::from(granted).saturating_sub(used).max(0);
        UsesLeft::Count(u32::try_from(left).unwrap_or(u32::MAX))
    });
    let value_left = cents(row, "value_cents")?.minus(cents(row, "value_used")?);
    Ok(NamedPass {
        person: parsed(row, "person_id")?,
        merchant: parsed(row, "merchant_id")?,
        followed: row.int("followed")? == 1,
        facts: PassFacts {
            id: parsed(row, "entitlement_id")?,
            state: chosen(row, "state")?,
            source: chosen(row, "source")?,
            window: window(row, &terms)?,
            left,
            value_left: value_left.map_err(|_| DbFault::TooLarge)?,
            course: match terms {
                ProductTerms::Course { run } => Some(run),
                ProductTerms::DropIn { .. }
                | ProductTerms::Pack { .. }
                | ProductTerms::Membership(_)
                | ProductTerms::GiftCard(_)
                | ProductTerms::Retail
                | ProductTerms::Fee
                | ProductTerms::Rental { .. } => None,
            },
            covers: Vec::new(),
            away: maybe_parsed(row, "away_from")?
                .zip(maybe_parsed(row, "away_until")?)
                .map(|(from, until)| Days { from, until }),
            stopped: row.int("stopped")? == 1,
            created_at: time(row, "created_at")?,
        },
        name: copy
            .into_iter()
            .map(|(language, copy)| (language, copy.name))
            .collect(),
        granted,
    })
}

impl<S: Sql> SqlRepos<'_, S> {
    /// All but those that were taken back, or only those in one state.
    fn passes_of(
        &self,
        people: &[Id<Person>],
        state: Option<PassState>,
    ) -> Result<Vec<NamedPass>, DbFault> {
        self.0.rows(
            passes!(
                "WHERE e.person_id IN (SELECT value FROM json_each(?1))
                   AND e.state <> 'void' AND (?2 IS NULL OR e.state = ?2)
                 ORDER BY e.created_at, e.entitlement_id"
            ),
            &[
                as_json(people)?,
                state
                    .as_ref()
                    .map(word)
                    .transpose()?
                    .unwrap_or(SqlValue::Null),
            ],
            pass,
        )
    }

    fn with_coverage(&self, mut pass: NamedPass) -> Result<NamedPass, DbFault> {
        pass.facts.covers = self.0.rows(
            "SELECT service_id, service_tag_id, appointment_option_id, studio_id
             FROM product_coverage
             WHERE product_id = (SELECT product_id FROM entitlements WHERE entitlement_id = ?)
             ORDER BY line",
            &[pass.facts.id.as_str().into()],
            |row| {
                Ok(Coverage {
                    service: maybe_parsed(row, "service_id")?,
                    tag: maybe_parsed(row, "service_tag_id")?,
                    option: maybe_parsed(row, "appointment_option_id")?,
                    studio: maybe_parsed(row, "studio_id")?,
                })
            },
        )?;
        Ok(pass)
    }
}

impl<S: Sql> PassRepo for SqlRepos<'_, S> {
    fn of(&self, person: &Id<Person>) -> Result<Vec<NamedPass>, DbFault> {
        let found = self.passes_of(slice::from_ref(person), None)?;
        found
            .into_iter()
            .map(|pass| self.with_coverage(pass))
            .collect()
    }

    fn active_of(&self, people: &[Id<Person>]) -> Result<Vec<NamedPass>, DbFault> {
        self.passes_of(people, Some(PassState::Active))
    }

    fn get(&self, id: &Id<Pass>) -> Result<Option<NamedPass>, DbFault> {
        let found = self.0.rows(
            passes!("WHERE e.entitlement_id = ?"),
            &[id.as_str().into()],
            pass,
        )?;
        first(found)
            .map(|pass| self.with_coverage(pass))
            .transpose()
    }

    fn used_by(&self, booking: &Id<Booking>) -> Result<Option<HeldUse>, DbFault> {
        let found = self.0.rows(
            "SELECT max(u.use_id) FILTER (WHERE u.uses > 0) AS use_id, u.entitlement_id,
               e.merchant_id, sum(u.uses) AS uses, sum(u.value_cents) AS value_cents
             FROM entitlement_uses AS u JOIN entitlements AS e USING (entitlement_id)
             WHERE u.booking_id = ?
             GROUP BY u.entitlement_id HAVING sum(u.uses) > 0 LIMIT 1",
            &[booking.as_str().into()],
            |row| {
                Ok(HeldUse {
                    id: parsed(row, "use_id")?,
                    pass: parsed(row, "entitlement_id")?,
                    merchant: parsed(row, "merchant_id")?,
                    uses: NonZeroU16::new(number(row, "uses")?)
                        .ok_or(DbFault::Corrupt { column: "uses" })?,
                    value: cents(row, "value_cents")?,
                })
            },
        )?;
        Ok(first(found))
    }

    fn is_split_of_unlimited(&self, pass: &Id<Pass>) -> Result<bool, DbFault> {
        let found = self.0.rows(
            "SELECT EXISTS (SELECT 1 FROM entitlements AS e
             WHERE e.entitlement_id = ? AND e.source = 'import'
               AND e.source_id LIKE 'split/unlimited/%') AS yes",
            &[pass.as_str().into()],
            |row| row.int("yes"),
        )?;
        Ok(found.first().is_some_and(|yes| *yes == 1))
    }

    fn last_of(&self, booking: &Id<Booking>) -> Result<Option<Id<Pass>>, DbFault> {
        let found = self.0.rows(
            "SELECT entitlement_id FROM entitlement_uses WHERE booking_id = ?
             ORDER BY at DESC, use_id DESC LIMIT 1",
            &[booking.as_str().into()],
            |row| parsed(row, "entitlement_id"),
        )?;
        Ok(first(found))
    }

    fn note_earned(&self, held: &Id<PassUse>, now: Timestamp) -> Result<bool, DbFault> {
        let added = self.0.run(
            "INSERT INTO earned_uses (use_id, at) VALUES (?, ?) ON CONFLICT DO NOTHING",
            &[held.as_str().into(), at(now)],
        )?;
        Ok(added > 0)
    }

    fn undo_earned(&self, held: &Id<PassUse>) -> Result<bool, DbFault> {
        let removed = self.0.run(
            "DELETE FROM earned_uses WHERE use_id = ?",
            &[held.as_str().into()],
        )?;
        Ok(removed > 0)
    }

    fn add_use(&self, line: &UseRow, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO entitlement_uses (use_id, entitlement_id, booking_id, uses, reason,
               value_cents, actor_id, at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                line.id.as_str().into(),
                line.pass.as_str().into(),
                line.booking.as_ref().map(Id::as_str).into(),
                line.uses.into(),
                word(&line.reason)?,
                line.value.get().into(),
                line.by.as_ref().map(Id::as_str).into(),
                at(now),
            ],
        )?;
        Ok(())
    }

    fn add(&self, new: &NewPass, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO entitlements (entitlement_id, person_id, product_id, merchant_id, source,
               source_id, uses_granted, value_cents, starts_on, expires_on, state, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'active', ?)",
            &[
                new.id.as_str().into(),
                new.person.as_str().into(),
                new.product.as_str().into(),
                new.merchant.as_str().into(),
                word(&new.source)?,
                new.source_id.as_deref().into(),
                new.uses.map(i64::from).into(),
                new.value.get().into(),
                maybe_day(new.from),
                maybe_day(new.until),
                at(now),
            ],
        )?;
        Ok(())
    }

    fn lower_value(&self, pass: &Id<Pass>, by: Cents) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE entitlements SET value_cents = value_cents - ? WHERE entitlement_id = ?",
            &[by.get().into(), pass.as_str().into()],
        )?;
        Ok(())
    }

    fn set_state(&self, pass: &Id<Pass>, state: PassState) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE entitlements SET state = ? WHERE entitlement_id = ?",
            &[word(&state)?, pass.as_str().into()],
        )?;
        Ok(())
    }

    fn is_held(&self, pass: &Id<Pass>, now: Timestamp) -> Result<bool, DbFault> {
        let held = self.0.rows(
            "SELECT 1 AS n FROM entitlement_uses AS u
             JOIN bookings USING (booking_id) JOIN sessions AS s USING (session_id)
             WHERE u.entitlement_id = ? AND s.ends_at > ?
               AND bookings.state IN ('held', 'offered', 'booked', 'attended')
             GROUP BY booking_id HAVING sum(u.uses) > 0 LIMIT 1",
            &[pass.as_str().into(), at(now)],
            |row| row.int("n"),
        )?;
        Ok(!held.is_empty())
    }

    fn freeze(&self, pass: &Id<Pass>, from: Date) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO entitlement_freezes (entitlement_id, from_on) VALUES (?, ?)
             ON CONFLICT DO UPDATE SET until_on = NULL",
            &[pass.as_str().into(), SqlValue::Text(from.to_string())],
        )?;
        Ok(())
    }

    fn unfreeze(&self, pass: &Id<Pass>, until: Date) -> Result<Option<Date>, DbFault> {
        let began = self.0.rows(
            "SELECT from_on FROM entitlement_freezes WHERE entitlement_id = ? AND until_on IS NULL",
            &[pass.as_str().into()],
            |row| parsed(row, "from_on"),
        )?;
        self.0.run(
            "UPDATE entitlement_freezes SET until_on = ?
             WHERE entitlement_id = ? AND until_on IS NULL",
            &[SqlValue::Text(until.to_string()), pass.as_str().into()],
        )?;
        Ok(first(began))
    }

    fn may_be_over(
        &self,
        today: Date,
        after: Option<&Id<Pass>>,
        most: u32,
    ) -> Result<Vec<Id<Pass>>, DbFault> {
        self.0.rows(
            "SELECT entitlement_id FROM entitlements AS e JOIN merchants AS m USING (merchant_id)
             WHERE e.state = 'active' AND m.state IN ('setup', 'live')
               AND entitlement_id > coalesce(?, '')
               AND NOT EXISTS (SELECT 1 FROM followed WHERE our_id = iif(e.source = 'membership',
                 substr(e.source_id, 1, instr(e.source_id, '/') - 1), e.entitlement_id))
               AND (e.expires_on < ? OR (e.starts_on IS NULL AND EXISTS
                 (SELECT 1 FROM entitlement_uses AS u WHERE u.entitlement_id = e.entitlement_id)))
             ORDER BY entitlement_id LIMIT ?",
            &[
                after.map(Id::as_str).into(),
                SqlValue::Text(today.to_string()),
                i64::from(most).into(),
            ],
            |row| parsed(row, "entitlement_id"),
        )
    }

    fn set_days(&self, pass: &Id<Pass>, from: Date, until: Date) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE entitlements SET starts_on = ?, expires_on = ? WHERE entitlement_id = ?",
            &[
                SqlValue::Text(from.to_string()),
                SqlValue::Text(until.to_string()),
                pass.as_str().into(),
            ],
        )?;
        Ok(())
    }
}
