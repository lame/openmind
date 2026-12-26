//! What people have a right to, and what they used of it.

use std::collections::BTreeMap;
use std::num::NonZeroU16;

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::id::{Booking, Id, Pass, PassUse, Person};
use openmind_core::money::Cents;
use openmind_core::pass::{PassFacts, UsedDays, UsesLeft, Window};
use openmind_core::product::{Coverage, Lasts, ProductTerms};
use openmind_ports::database::{DbFault, Row, Sql, SqlValue};
use openmind_ports::repos::passes::{HeldUse, NamedPass, PassRepo, UseRow};
use serde::Deserialize;

use super::SqlRepos;
use crate::columns::{at, chosen, first, json, maybe_parsed, number, parsed, time, word};

/// A pass is only held by bookings that did not give it back, so only their days count.
macro_rules! passes {
    ($rest:literal) => {
        concat!(
            "SELECT e.entitlement_id, e.product_id, e.source, e.state, e.uses_granted,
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
                  GROUP BY booking_id HAVING sum(u.uses) > 0)) AS last_used
             FROM entitlements AS e JOIN products AS p USING (product_id) ",
            $rest
        )
    };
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
fn lasts(terms: &ProductTerms) -> Lasts {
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
        let found = self.0.rows(
            passes!(
                "WHERE e.person_id = ? AND e.state <> 'void' ORDER BY e.created_at, e.entitlement_id"
            ),
            &[person.as_str().into()],
            pass,
        )?;
        found
            .into_iter()
            .map(|pass| self.with_coverage(pass))
            .collect()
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
