//! Who has a place in which session.

use std::collections::BTreeMap;

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_contract::schedule::{SeriesReach, SessionClient};
use openmind_core::booking::{Attendance, PayWish, Places};
use openmind_core::id::{AppointmentOption, Booking, Id, Order, Person, Series, Session, Studio};
use openmind_core::pass::Wish;
use openmind_core::schedule::Slot;
use openmind_ports::database::{DbFault, Row, Sql, SqlValue};
use openmind_ports::repos::Saved;
use openmind_ports::repos::bookings::{
    BookingRepo, BookingRow, Filled, PaidWith, Reached, RosterRow, VisitRow,
};
use openmind_ports::repos::orders::BookingPart;
use openmind_ports::repos::people::PersonName;

use super::SqlRepos;
use super::schedule::session;
use crate::columns::{
    at, chosen, first, maybe_at, maybe_parsed, maybe_time, number, parsed, saved, time, word,
};

/// With names of their own, because a session has a state and a version too. What was bought for a
/// booking as a pass pays for it only while a visit is taken from a pass. A bill is for that one visit.
macro_rules! booking_columns {
    () => {
        "b.booking_id, b.session_id, b.person_id, b.booked_by, b.attendance_mode,
         b.state AS booking_state, b.source, b.hold_expires_at, b.waitlist_order, b.cancelled_at,
         b.checked_in_at, b.created_at, b.version AS booking_version,
         CASE
           WHEN EXISTS (SELECT 1 FROM booking_orders AS o JOIN orders USING (order_id)
             WHERE o.booking_id = b.booking_id AND orders.state = 'awaiting_payment'
               AND orders.channel = 'billing' AND o.part <> 'fee')
             THEN 'bill'
           WHEN EXISTS (SELECT 1 FROM booking_orders AS o JOIN orders USING (order_id)
             WHERE o.booking_id = b.booking_id AND orders.state IN ('paid', 'part_refunded')
               AND o.part NOT IN ('deposit', 'fee')
               AND (orders.channel = 'billing'
                 OR (SELECT sum(uses) FROM entitlement_uses AS u
                     WHERE u.booking_id = b.booking_id) > 0
                 OR NOT EXISTS (SELECT 1 FROM order_lines AS l WHERE l.order_id = o.order_id
                   AND l.fulfil_json IN ('{\"type\":\"pass\"}', '{\"type\":\"membership\"}'))))
             THEN 'order'
           WHEN EXISTS (SELECT 1 FROM booking_orders AS o JOIN orders USING (order_id)
             WHERE o.booking_id = b.booking_id AND orders.state IN ('paid', 'part_refunded')
               AND o.part = 'deposit')
             THEN 'deposit'
           WHEN (SELECT sum(uses) FROM entitlement_uses AS u WHERE u.booking_id = b.booking_id) > 0
             THEN 'pass'
           WHEN EXISTS (SELECT 1 FROM booking_orders AS o JOIN orders USING (order_id)
             WHERE o.booking_id = b.booking_id AND orders.state = 'void'
               AND orders.channel = 'billing' AND o.part <> 'fee')
             THEN 'let_go'
           ELSE 'nothing'
         END AS payment"
    };
}

pub(super) use booking_columns;

macro_rules! visits {
    ($rest:literal) => {
        concat!(
            "SELECT ",
            booking_columns!(),
            ", s.service_id, s.studio_id, s.series_id, s.series_on, s.room_id, s.starts_at,
               s.ends_at, s.local_on, s.local_time, s.capacity, s.online_capacity, s.state,
               s.changed_fields, s.cancelled_reason, s.version, s.appointment_option_id,
               s.standing_id, s.standing_on, s.course_run_id,
               a.before_minutes + coalesce(h.travel_minutes, 0) AS before_minutes,
               a.after_minutes + coalesce(h.travel_minutes, 0) AS after_minutes,
               s.client_place_id,
               (SELECT person_id FROM session_staff AS t
                WHERE t.session_id = s.session_id AND t.duty = 'lead') AS instructor_id
             FROM bookings AS b JOIN sessions AS s USING (session_id)
             LEFT JOIN appointment_options AS a USING (appointment_option_id)
             LEFT JOIN client_places AS h ON h.client_place_id = s.client_place_id ",
            $rest
        )
    };
}

/// ?1 is the time now. A hold that ran out takes no place.
macro_rules! filled_columns {
    () => {
        "count(*) FILTER (WHERE b.attendance_mode = 'in_person' AND (b.state IN
             ('booked', 'attended', 'no_show') OR b.hold_expires_at > ?1)) AS in_person,
         count(*) FILTER (WHERE b.attendance_mode = 'online' AND (b.state IN
             ('booked', 'attended', 'no_show') OR b.hold_expires_at > ?1)) AS online,
         count(*) FILTER (WHERE b.state IN ('held', 'offered')
             AND b.hold_expires_at > ?1) AS kept,
         count(*) FILTER (WHERE b.state = 'waitlisted') AS waiting"
    };
}

pub(super) fn booking(row: &dyn Row) -> Result<BookingRow, DbFault> {
    Ok(BookingRow {
        id: parsed(row, "booking_id")?,
        session: parsed(row, "session_id")?,
        person: parsed(row, "person_id")?,
        booked_by: maybe_parsed(row, "booked_by")?,
        mode: chosen::<Attendance>(row, "attendance_mode")?,
        state: chosen(row, "booking_state")?,
        source: chosen(row, "source")?,
        runs_out_at: maybe_time(row, "hold_expires_at")?,
        waitlist_order: row.maybe_int("waitlist_order")?,
        cancelled_at: maybe_time(row, "cancelled_at")?,
        checked_in_at: maybe_time(row, "checked_in_at")?,
        created_at: time(row, "created_at")?,
        version: number(row, "booking_version")?,
    })
}

fn payment(row: &dyn Row) -> Result<PaidWith, DbFault> {
    match row.text("payment")?.as_str() {
        "pass" => Ok(PaidWith::Pass),
        "order" => Ok(PaidWith::Order),
        "bill" => Ok(PaidWith::Bill),
        "deposit" => Ok(PaidWith::Deposit),
        "let_go" => Ok(PaidWith::LetGo),
        "nothing" => Ok(PaidWith::Nothing),
        _ => Err(DbFault::Corrupt { column: "payment" }),
    }
}

fn filled(row: &dyn Row) -> Result<Filled, DbFault> {
    Ok(Filled {
        taken: Places {
            in_person: number(row, "in_person")?,
            online: number(row, "online")?,
        },
        kept: number(row, "kept")?,
        waiting: number(row, "waiting")?,
    })
}

fn visit(row: &dyn Row) -> Result<VisitRow, DbFault> {
    Ok(VisitRow {
        booking: booking(row)?,
        session: session(row)?,
        payment: payment(row)?,
    })
}

impl<S: Sql> BookingRepo for SqlRepos<'_, S> {
    fn get(&self, id: &Id<Booking>) -> Result<Option<BookingRow>, DbFault> {
        let found = self.0.rows(
            concat!(
                "SELECT ",
                booking_columns!(),
                " FROM bookings AS b WHERE b.booking_id = ?"
            ),
            &[id.as_str().into()],
            booking,
        )?;
        Ok(first(found))
    }

    fn live(
        &self,
        session: &Id<Session>,
        person: &Id<Person>,
    ) -> Result<Option<BookingRow>, DbFault> {
        let found = self.0.rows(
            concat!(
                "SELECT ",
                booking_columns!(),
                " FROM bookings AS b WHERE b.session_id = ? AND b.person_id = ?
                    AND b.state NOT IN ('cancelled', 'late_cancelled')"
            ),
            &[session.as_str().into(), person.as_str().into()],
            booking,
        )?;
        Ok(first(found))
    }

    fn late(
        &self,
        session: &Id<Session>,
        person: Option<&Id<Person>>,
    ) -> Result<Vec<BookingRow>, DbFault> {
        self.0.rows(
            concat!(
                "SELECT ",
                booking_columns!(),
                " FROM bookings AS b WHERE b.session_id = ?1 AND b.state = 'late_cancelled'
                    AND (?2 IS NULL OR b.person_id = ?2)
                  ORDER BY b.created_at, b.booking_id"
            ),
            &[session.as_str().into(), person.map(Id::as_str).into()],
            booking,
        )
    }

    fn late_at(
        &self,
        option: &Id<AppointmentOption>,
        starts_at: Timestamp,
        person: &Id<Person>,
    ) -> Result<Vec<BookingRow>, DbFault> {
        self.0.rows(
            concat!(
                "SELECT ",
                booking_columns!(),
                " FROM bookings AS b JOIN sessions AS s USING (session_id)
                  WHERE b.person_id = ? AND b.state = 'late_cancelled' AND s.starts_at = ?
                    AND s.appointment_option_id = ?
                  ORDER BY b.created_at, b.booking_id"
            ),
            &[
                person.as_str().into(),
                at(starts_at),
                option.as_str().into(),
            ],
            booking,
        )
    }

    fn live_in(&self, session: &Id<Session>) -> Result<Vec<BookingRow>, DbFault> {
        self.0.rows(
            concat!(
                "SELECT ",
                booking_columns!(),
                " FROM bookings AS b WHERE b.session_id = ?
                    AND b.state NOT IN ('cancelled', 'late_cancelled')
                  ORDER BY b.created_at, b.booking_id"
            ),
            &[session.as_str().into()],
            booking,
        )
    }

    fn add(&self, new: &BookingRow) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO bookings (booking_id, session_id, person_id, booked_by, attendance_mode,
               state, source, hold_expires_at, waitlist_order, created_at, version)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                new.id.as_str().into(),
                new.session.as_str().into(),
                new.person.as_str().into(),
                new.booked_by.as_ref().map(Id::as_str).into(),
                word(&new.mode)?,
                word(&new.state)?,
                word(&new.source)?,
                maybe_at(new.runs_out_at),
                new.waitlist_order.into(),
                at(new.created_at),
                i64::from(new.version).into(),
            ],
        )?;
        Ok(())
    }

    fn change(&self, row: &BookingRow) -> Result<Saved, DbFault> {
        let changed = self.0.run(
            "UPDATE bookings SET attendance_mode = ?, state = ?, hold_expires_at = ?,
               waitlist_order = ?, cancelled_at = ?, checked_in_at = ?, version = version + 1
             WHERE booking_id = ? AND version = ?",
            &[
                word(&row.mode)?,
                word(&row.state)?,
                maybe_at(row.runs_out_at),
                row.waitlist_order.into(),
                maybe_at(row.cancelled_at),
                maybe_at(row.checked_in_at),
                row.id.as_str().into(),
                i64::from(row.version).into(),
            ],
        )?;
        Ok(saved(changed))
    }

    fn kept_for(&self, person: &Id<Person>, now: Timestamp) -> Result<u32, DbFault> {
        let found = self.0.rows(
            "SELECT count(*) AS n FROM bookings
             WHERE coalesce(booked_by, person_id) = ? AND state = 'held' AND hold_expires_at > ?",
            &[person.as_str().into(), at(now)],
            |row| number(row, "n"),
        )?;
        Ok(first(found).unwrap_or(0))
    }

    fn held_by(&self, person: &Id<Person>, now: Timestamp) -> Result<Vec<BookingRow>, DbFault> {
        self.0.rows(
            concat!(
                "SELECT ",
                booking_columns!(),
                " FROM bookings AS b WHERE b.person_id = ? AND b.state = 'held'
                    AND b.hold_expires_at > ? ORDER BY b.hold_expires_at, b.booking_id"
            ),
            &[person.as_str().into(), at(now)],
            booking,
        )
    }

    fn tie(
        &self,
        booking: &Id<Booking>,
        order: &Id<Order>,
        part: BookingPart,
    ) -> Result<(), DbFault> {
        self.0.run(
            "DELETE FROM booking_orders WHERE booking_id = ? AND EXISTS (
               SELECT 1 FROM orders AS o WHERE o.order_id = booking_orders.order_id
                 AND o.paid_at IS NULL AND o.channel <> 'billing')",
            &[booking.as_str().into()],
        )?;
        self.0.run(
            "INSERT INTO booking_orders (booking_id, order_id, part) VALUES (?, ?, ?)
             ON CONFLICT (booking_id, part) WHERE part <> 'fee' DO UPDATE
             SET order_id = excluded.order_id",
            &[booking.as_str().into(), order.as_str().into(), word(&part)?],
        )?;
        Ok(())
    }

    fn untie(&self, booking: &Id<Booking>) -> Result<(), DbFault> {
        self.0.run(
            "DELETE FROM booking_orders WHERE part IN ('whole', 'deposit') AND booking_id IN (
               SELECT o.booking_id FROM bookings AS b
               JOIN bookings AS o USING (session_id, person_id) WHERE b.booking_id = ?)
               AND EXISTS (SELECT 1 FROM orders AS o WHERE o.order_id = booking_orders.order_id
                 AND o.paid_at IS NULL AND o.channel <> 'billing')",
            &[booking.as_str().into()],
        )?;
        Ok(())
    }

    fn order_of(&self, booking: &Id<Booking>) -> Result<Option<Id<Order>>, DbFault> {
        let found = self.0.rows(
            "SELECT order_id FROM booking_orders JOIN orders USING (order_id)
             WHERE booking_id = ? AND part IN ('whole', 'deposit') AND channel <> 'billing'",
            &[booking.as_str().into()],
            |row| parsed(row, "order_id"),
        )?;
        Ok(first(found))
    }

    fn open_orders(
        &self,
        session: &Id<Session>,
        person: &Id<Person>,
    ) -> Result<Vec<Id<Order>>, DbFault> {
        self.0.rows(
            "SELECT t.order_id FROM bookings AS b JOIN booking_orders AS t USING (booking_id)
             JOIN orders AS o USING (order_id)
             WHERE b.session_id = ? AND b.person_id = ? AND t.part IN ('whole', 'deposit')
               AND o.state = 'awaiting_payment' AND o.channel <> 'billing' ORDER BY t.order_id",
            &[session.as_str().into(), person.as_str().into()],
            |row| parsed(row, "order_id"),
        )
    }

    fn paid_with(&self, order: &Id<Order>) -> Result<Vec<BookingRow>, DbFault> {
        self.0.rows(
            concat!(
                "SELECT ",
                booking_columns!(),
                " FROM bookings AS b JOIN booking_orders AS t USING (booking_id)
                  JOIN orders AS o USING (order_id)
                  WHERE t.order_id = ? AND t.part IN ('whole', 'deposit') AND o.channel <> 'billing'
                  ORDER BY b.booking_id"
            ),
            &[order.as_str().into()],
            booking,
        )
    }

    fn filled(
        &self,
        session: &Id<Session>,
        but: &Id<Person>,
        now: Timestamp,
    ) -> Result<Filled, DbFault> {
        let found = self.0.rows(
            concat!(
                "SELECT ",
                filled_columns!(),
                " FROM bookings AS b WHERE b.session_id = ?2 AND b.person_id <> ?3"
            ),
            &[at(now), session.as_str().into(), but.as_str().into()],
            filled,
        )?;
        Ok(first(found).unwrap_or_default())
    }

    fn filled_between(
        &self,
        studio: &Id<Studio>,
        (from, to): (Date, Date),
        now: Timestamp,
    ) -> Result<BTreeMap<Id<Session>, Filled>, DbFault> {
        let found = self.0.rows(
            concat!(
                "SELECT b.session_id, ",
                filled_columns!(),
                " FROM sessions AS s JOIN bookings AS b USING (session_id)
                  WHERE s.studio_id = ?2 AND s.local_on BETWEEN ?3 AND ?4
                    AND b.state NOT IN ('cancelled', 'late_cancelled')
                  GROUP BY b.session_id"
            ),
            &[
                at(now),
                studio.as_str().into(),
                SqlValue::Text(from.to_string()),
                SqlValue::Text(to.to_string()),
            ],
            |row| Ok((parsed(row, "session_id")?, filled(row)?)),
        )?;
        Ok(found.into_iter().collect())
    }

    fn series_reach(
        &self,
        series: &Id<Series>,
        from: Date,
        now: Timestamp,
    ) -> Result<SeriesReach, DbFault> {
        let found = self.0.rows(
            "SELECT count(DISTINCT s.session_id) AS sessions,
               count(DISTINCT CASE WHEN b.state IN ('booked', 'attended', 'no_show')
                 OR b.hold_expires_at > ?3 THEN b.booking_id END) AS bookings,
               count(DISTINCT CASE WHEN b.state = 'waitlisted' THEN b.person_id END) AS waiting
             FROM sessions AS s LEFT JOIN bookings AS b USING (session_id)
             WHERE s.series_id = ?1 AND s.series_on >= ?2
               AND s.state IN ('draft', 'open')",
            &[
                series.as_str().into(),
                SqlValue::Text(from.to_string()),
                at(now),
            ],
            |row| {
                Ok(SeriesReach {
                    sessions: number(row, "sessions")?,
                    bookings: number(row, "bookings")?,
                    waiting: number(row, "waiting")?,
                })
            },
        )?;
        Ok(first(found).unwrap_or(SeriesReach {
            sessions: 0,
            bookings: 0,
            waiting: 0,
        }))
    }

    fn private_clients(
        &self,
        studio: &Id<Studio>,
        (from, to): (Date, Date),
        now: Timestamp,
    ) -> Result<BTreeMap<Id<Session>, SessionClient>, DbFault> {
        let found = self.0.rows(
            "SELECT s.session_id, b.booking_id, b.person_id, p.given_name, p.family_name
             FROM sessions AS s JOIN bookings AS b USING (session_id)
             JOIN people AS p USING (person_id)
             WHERE s.studio_id = ?1 AND s.local_on BETWEEN ?2 AND ?3
               AND s.appointment_option_id IS NOT NULL
               AND (b.state IN ('booked', 'attended', 'no_show') OR b.hold_expires_at > ?4)
               AND b.state NOT IN ('cancelled', 'late_cancelled', 'waitlisted')
             ORDER BY s.session_id, b.created_at DESC, b.booking_id DESC",
            &[
                studio.as_str().into(),
                SqlValue::Text(from.to_string()),
                SqlValue::Text(to.to_string()),
                at(now),
            ],
            |row| {
                Ok((
                    parsed::<Id<Session>>(row, "session_id")?,
                    SessionClient {
                        booking_id: parsed(row, "booking_id")?,
                        person_id: parsed(row, "person_id")?,
                        given_name: row.text("given_name")?,
                        family_name: row.text("family_name")?,
                    },
                ))
            },
        )?;
        let mut clients = BTreeMap::new();
        for (session, client) in found {
            clients.entry(session).or_insert(client);
        }
        Ok(clients)
    }

    fn clash(
        &self,
        person: &Id<Person>,
        slot: &Slot,
        but: &Id<Session>,
        now: Timestamp,
    ) -> Result<Option<Id<Session>>, DbFault> {
        let found = self.0.rows(
            "SELECT s.session_id FROM bookings AS b JOIN sessions AS s USING (session_id)
             WHERE b.person_id = ? AND b.state IN ('held', 'offered', 'booked', 'attended')
               AND s.state = 'open' AND s.ends_at > ? AND s.starts_at < ? AND s.session_id <> ?
               AND (b.hold_expires_at IS NULL OR b.hold_expires_at > ?)
             ORDER BY s.starts_at LIMIT 1",
            &[
                person.as_str().into(),
                at(slot.starts_at),
                at(slot.ends_at),
                but.as_str().into(),
                at(now),
            ],
            |row| parsed(row, "session_id"),
        )?;
        Ok(first(found))
    }

    fn has_any(&self, session: &Id<Session>) -> Result<bool, DbFault> {
        let found = self.0.rows(
            "SELECT 1 AS n FROM bookings WHERE session_id = ? LIMIT 1",
            &[session.as_str().into()],
            |row| row.int("n"),
        )?;
        Ok(!found.is_empty())
    }

    fn first_in_line(
        &self,
        session: &Id<Session>,
        mode: Attendance,
    ) -> Result<Option<BookingRow>, DbFault> {
        let found = self.0.rows(
            concat!(
                "SELECT ",
                booking_columns!(),
                " FROM bookings AS b WHERE b.session_id = ? AND b.state = 'waitlisted'
                    AND b.attendance_mode = ?
                  ORDER BY b.waitlist_order, b.booking_id LIMIT 1"
            ),
            &[session.as_str().into(), word(&mode)?],
            booking,
        )?;
        Ok(first(found))
    }

    fn wish(&self, booking: &Id<Booking>) -> Result<Option<PayWish>, DbFault> {
        let found = self.0.rows(
            "SELECT pays, entitlement_id FROM booking_wishes WHERE booking_id = ?",
            &[booking.as_str().into()],
            |row| {
                let pass = maybe_parsed(row, "entitlement_id")?;
                match (row.text("pays")?.as_str(), pass) {
                    ("pass", Some(pass)) => Ok(PayWish::Pass(Wish::This(pass))),
                    ("desk", None) => Ok(PayWish::AtDesk),
                    ("pass_or_desk", None) => Ok(PayWish::PassOrDesk),
                    _ => Err(DbFault::Corrupt { column: "pays" }),
                }
            },
        )?;
        Ok(first(found))
    }

    fn set_wish(&self, booking: &Id<Booking>, wish: &PayWish) -> Result<(), DbFault> {
        let (how, pass) = match wish {
            PayWish::Pass(Wish::Best) => return Ok(()),
            PayWish::Pass(Wish::This(pass)) => ("pass", Some(pass.as_str())),
            PayWish::PassOrDesk => ("pass_or_desk", None),
            PayWish::AtDesk => ("desk", None),
        };
        self.0.run(
            "INSERT INTO booking_wishes (booking_id, pays, entitlement_id) VALUES (?, ?, ?)
             ON CONFLICT DO UPDATE SET pays = excluded.pays, entitlement_id = excluded.entitlement_id",
            &[booking.as_str().into(), how.into(), pass.into()],
        )?;
        Ok(())
    }

    fn with_line(
        &self,
        after: Option<&Id<Session>>,
        now: Timestamp,
        most: u32,
    ) -> Result<Vec<Id<Session>>, DbFault> {
        self.0.rows(
            // With `UNION` alone, SQLite would read every booking to put them in order.
            "SELECT session_id FROM sessions
             WHERE session_id IN (
                 SELECT session_id FROM bookings WHERE state = 'waitlisted'
                 UNION ALL SELECT session_id FROM bookings
                 WHERE hold_expires_at IS NOT NULL AND state = 'offered')
               AND state = 'open' AND starts_at > ? AND session_id > ?
             ORDER BY session_id LIMIT ?",
            &[
                at(now),
                after.map_or("", Id::as_str).into(),
                i64::from(most).into(),
            ],
            |row| parsed(row, "session_id"),
        )
    }

    fn offered_after(
        &self,
        session: &Id<Session>,
        last: Timestamp,
    ) -> Result<Vec<BookingRow>, DbFault> {
        self.0.rows(
            concat!(
                "SELECT ",
                booking_columns!(),
                " FROM bookings AS b WHERE b.session_id = ? AND b.state = 'offered'
                    AND b.hold_expires_at > ?"
            ),
            &[session.as_str().into(), at(last)],
            booking,
        )
    }

    fn line_ends(&self, session: &Id<Session>) -> Result<Option<(i64, i64)>, DbFault> {
        let found = self.0.rows(
            "SELECT min(waitlist_order) AS lowest, max(waitlist_order) AS highest
             FROM bookings WHERE session_id = ? AND state = 'waitlisted'",
            &[session.as_str().into()],
            |row| Ok(row.maybe_int("lowest")?.zip(row.maybe_int("highest")?)),
        )?;
        Ok(first(found).flatten())
    }

    fn run_out(
        &self,
        session: Option<&Id<Session>>,
        now: Timestamp,
        most: u32,
    ) -> Result<Vec<BookingRow>, DbFault> {
        self.0.rows(
            concat!(
                "SELECT ",
                booking_columns!(),
                " FROM bookings AS b
                  WHERE b.hold_expires_at IS NOT NULL AND b.hold_expires_at <= ?1
                    AND (?2 IS NULL OR b.session_id = ?2)
                  ORDER BY b.hold_expires_at, b.booking_id LIMIT ?3"
            ),
            &[
                at(now),
                session.map(Id::as_str).into(),
                i64::from(most).into(),
            ],
            booking,
        )
    }

    fn next_run_out(&self) -> Result<Option<Timestamp>, DbFault> {
        let found = self.0.rows(
            "SELECT min(hold_expires_at) AS next FROM bookings WHERE hold_expires_at IS NOT NULL",
            &[],
            |row| maybe_time(row, "next"),
        )?;
        Ok(first(found).flatten())
    }

    fn ended(
        &self,
        reached: Option<&Reached>,
        until: Timestamp,
        most: u32,
    ) -> Result<Vec<Reached>, DbFault> {
        let (ends_at, session) = match reached {
            Some(reached) => (at(reached.ends_at), reached.session.as_str()),
            None => (0.into(), ""),
        };
        self.0.rows(
            "SELECT session_id, ends_at FROM sessions
             WHERE state = 'finished' AND ends_at <= ?3 AND (ends_at, session_id) > (?1, ?2)
             ORDER BY ends_at, session_id LIMIT ?4",
            &[ends_at, session.into(), at(until), i64::from(most).into()],
            |row| {
                Ok(Reached {
                    ends_at: time(row, "ends_at")?,
                    session: parsed(row, "session_id")?,
                })
            },
        )
    }

    fn note_own_check_in(&self, booking: &Id<Booking>, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO own_check_ins (booking_id, at) VALUES (?, ?)
             ON CONFLICT (booking_id) DO UPDATE SET at = excluded.at",
            &[booking.as_str().into(), at(now)],
        )?;
        Ok(())
    }

    fn roster(&self, session: &Id<Session>) -> Result<Vec<RosterRow>, DbFault> {
        self.0.rows(
            concat!(
                "SELECT ",
                booking_columns!(),
                ", p.given_name, p.family_name,
                   NOT EXISTS (SELECT 1 FROM bookings AS e WHERE e.person_id = b.person_id
                     AND e.state = 'attended' AND e.booking_id <> b.booking_id) AS is_first,
                   (SELECT photo_file_id FROM person_photos WHERE person_id = b.person_id) AS photo,
                   EXISTS (SELECT 1 FROM own_check_ins AS c WHERE c.booking_id = b.booking_id
                     AND c.at = b.checked_in_at) AS is_own
                 FROM bookings AS b JOIN people AS p USING (person_id)
                 WHERE b.session_id = ? AND b.state <> 'cancelled'
                 ORDER BY lower(p.family_name), lower(p.given_name), b.booking_id"
            ),
            &[session.as_str().into()],
            |row| {
                Ok(RosterRow {
                    booking: booking(row)?,
                    name: PersonName {
                        given: row.text("given_name")?,
                        family: row.text("family_name")?,
                    },
                    is_first_visit: row.int("is_first")? == 1,
                    is_own_check_in: row.int("is_own")? == 1,
                    payment: payment(row)?,
                    photo: maybe_parsed(row, "photo")?,
                })
            },
        )
    }

    fn coming(
        &self,
        person: &Id<Person>,
        after: Timestamp,
        most: u32,
    ) -> Result<Vec<VisitRow>, DbFault> {
        self.0.rows(
            visits!(
                "WHERE b.person_id = ? AND s.ends_at > ?
                   AND (b.state <> 'cancelled'
                     OR (s.state = 'cancelled' AND s.capacity + s.online_capacity > 0))
                 ORDER BY s.starts_at, b.booking_id LIMIT ?"
            ),
            &[person.as_str().into(), at(after), i64::from(most).into()],
            visit,
        )
    }

    fn past(
        &self,
        person: &Id<Person>,
        before: Timestamp,
        most: u32,
    ) -> Result<Vec<VisitRow>, DbFault> {
        self.0.rows(
            visits!(
                "WHERE b.person_id = ? AND s.ends_at <= ?
                   AND b.state IN ('booked', 'attended', 'no_show', 'late_cancelled')
                 ORDER BY s.starts_at DESC, b.booking_id LIMIT ?"
            ),
            &[person.as_str().into(), at(before), i64::from(most).into()],
            visit,
        )
    }
}
