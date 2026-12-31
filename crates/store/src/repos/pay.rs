//! What people who work here are paid.

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_contract::pay::PayPaid;
use openmind_core::booking::TO_SET_RIGHT;
use openmind_core::id::{Id, PayAgreement, PayExtra, PayStatement, Person, Studio};
use openmind_core::money::Cents;
use openmind_core::pay::{Agreed, Extra, Known, OwedLine, Paid, PayAbout, Taught};
use openmind_ports::database::{DbFault, Row, Sql, SqlValue};
use openmind_ports::repos::pay::{Done, HoldKey, Of, PayRepo, StatementRow, WorkAsked};

use super::SqlRepos;
use crate::columns::{
    as_json, at, cents, chosen, first, json, maybe_parsed, number, parsed, time, word,
};

fn day(day: Date) -> SqlValue {
    day.to_string().as_str().into()
}

fn maybe<K: openmind_core::id::Kind>(id: Option<&Id<K>>) -> SqlValue {
    id.map(Id::as_str).into()
}

/// Reads whose a row is, and what it says.
fn of<T>(
    read: impl Fn(&dyn Row) -> Result<T, DbFault>,
) -> impl Fn(&dyn Row) -> Result<Of<T>, DbFault> {
    move |row| {
        Ok(Of {
            person: parsed(row, "person_id")?,
            what: read(row)?,
        })
    }
}

fn agreed(row: &dyn Row) -> Result<Agreed, DbFault> {
    Ok(Agreed {
        id: parsed(row, "agreement_id")?,
        service: maybe_parsed(row, "service_id")?,
        terms: json(row, "terms_json")?,
        from: parsed(row, "from_on")?,
        until: maybe_parsed(row, "until_on")?,
    })
}

/// The sessions that someone gave, with who came and what that was worth. `?1` is the studio, `?2` the
/// person, `?3` to `?4` the days, and `?5` a day before now. Until then who came can be set
/// right, and from then on a place that nobody marked counts as a visit. The value is that of the
/// uses, as in the reports, and of what was paid after a deposit, which gives no pass.
/// What was refunded still counts, as it does for a visit.
///
/// Whoever cancels a private session late has it called off, and still cancelled late.
const TAUGHT: &str = "
    SELECT t.person_id, s.session_id, s.service_id, s.local_on, s.ends_at,
      (s.ends_at - s.starts_at) / 60000 AS minutes, s.state <> 'cancelled' AS took_place,
      (SELECT json_extract(said.value, '$.name')
       FROM services, json_each(services.copy_json) AS said
         LEFT JOIN company ON company.default_locale = said.key
       WHERE services.service_id = s.service_id
       ORDER BY company.default_locale IS NULL LIMIT 1) AS label,
      (SELECT count(*) FROM bookings AS b WHERE b.session_id = s.session_id
         AND s.state <> 'cancelled' AND (b.state = 'attended'
           OR b.state = 'booked' AND s.ends_at <= ?5)) AS came,
      (SELECT count(*) FROM bookings AS b WHERE b.session_id = s.session_id
         AND b.state IN ('no_show', 'late_cancelled')) AS missed,
      (SELECT coalesce(sum(u.value_cents), 0)
       FROM bookings AS b JOIN entitlement_uses AS u USING (booking_id)
       WHERE b.session_id = s.session_id)
      + (SELECT coalesce(sum(l.total_cents - l.tax_cents), 0)
         FROM bookings AS b JOIN booking_orders AS r USING (booking_id)
           JOIN orders AS o USING (order_id) JOIN order_lines AS l USING (order_id)
         WHERE b.session_id = s.session_id AND r.part = 'rest' AND o.paid_at IS NOT NULL
           AND o.state <> 'void') AS brought_cents,
      (SELECT count(*) FROM bookings AS b WHERE b.session_id = s.session_id
         AND s.state <> 'cancelled' AND (b.state = 'attended'
           OR b.state = 'booked' AND s.ends_at <= ?5)
         AND (SELECT sum(u.uses) FROM entitlement_uses AS u JOIN entitlements AS e
                USING (entitlement_id)
              WHERE u.booking_id = b.booking_id
                AND (e.source = 'membership' OR e.uses_granted IS NULL
                  OR (e.source = 'import' AND e.source_id LIKE 'split/%'
                    AND (e.source_id LIKE 'split/unlimited/%'
                      OR EXISTS (SELECT 1 FROM products AS p WHERE p.product_id = e.product_id
                        AND p.kind = 'membership'))))) > 0) AS member_visits
    FROM sessions AS s JOIN session_staff AS t ON t.session_id = s.session_id AND t.duty = 'lead'
    WHERE s.studio_id = ?1 AND (?2 IS NULL OR t.person_id = ?2) AND s.local_on BETWEEN ?3 AND ?4
      AND (s.state IN ('open', 'finished')
        OR s.state = 'cancelled' AND s.appointment_option_id IS NOT NULL AND EXISTS (
          SELECT 1 FROM bookings AS b
          WHERE b.session_id = s.session_id AND b.state = 'late_cancelled'))
      AND NOT EXISTS (
        SELECT 1 FROM studios JOIN merchant_lines AS m USING (merchant_id)
          JOIN services AS v ON v.service_id = s.service_id
        WHERE studios.studio_id = s.studio_id
          AND m.line = CASE
            WHEN s.appointment_option_id IS NOT NULL THEN 'private_sessions'
            WHEN s.course_run_id IS NOT NULL THEN 'workshops'
            WHEN v.kind IN ('course', 'workshop') THEN 'workshops'
            WHEN v.kind IN ('appointment', 'rental') THEN 'private_sessions'
            ELSE 'classes' END
          AND (m.live_from_at IS NULL OR m.live_from_at > s.ends_at))
    ORDER BY t.person_id, s.starts_at, s.session_id";

fn taught(row: &dyn Row, now: Timestamp) -> Result<Taught, DbFault> {
    let ends_at = time(row, "ends_at")?;
    let known = if ends_at > now {
        Known::Ahead
    } else if now.duration_since(ends_at) < TO_SET_RIGHT {
        Known::NotFinal
    } else {
        Known::Final
    };
    Ok(Taught {
        session: parsed(row, "session_id")?,
        service: parsed(row, "service_id")?,
        label: row.maybe_text("label")?.unwrap_or_default(),
        day: parsed(row, "local_on")?,
        minutes: number(row, "minutes")?,
        came: number(row, "came")?,
        missed: number(row, "missed")?,
        brought_in: cents(row, "brought_cents")?,
        member_visits: number(row, "member_visits")?,
        known,
        took_place: row.int("took_place")? != 0,
    })
}

fn extra(row: &dyn Row) -> Result<Extra, DbFault> {
    Ok(Extra {
        id: parsed(row, "pay_extra_id")?,
        day: parsed(row, "on_day")?,
        label: row.text("label")?,
        amount: cents(row, "amount_cents")?,
    })
}

fn statement(row: &dyn Row) -> Result<StatementRow, DbFault> {
    let paid = maybe_parsed(row, "paid_on")?;
    let paid = paid.map(|on| {
        Ok(PayPaid {
            on,
            how: chosen(row, "paid_how")?,
        })
    });
    Ok(StatementRow {
        id: parsed(row, "statement_id")?,
        person: parsed(row, "person_id")?,
        studio: parsed(row, "studio_id")?,
        from: parsed(row, "from_on")?,
        until: parsed(row, "until_on")?,
        total: cents(row, "total_cents")?,
        carried: cents(row, "carried_cents")?,
        to_pay: cents(row, "to_pay_cents")?,
        paid: paid.transpose()?,
    })
}

/// The kind and the id of a line, as they are kept.
fn kept(about: &PayAbout) -> (&'static str, String) {
    match about {
        PayAbout::Session(id) => ("session", id.to_string()),
        PayAbout::Hours(monday) => ("hours", monday.to_string()),
        PayAbout::Salary(monday) => ("salary", monday.to_string()),
        PayAbout::Extra(id) => ("extra", id.to_string()),
    }
}

fn about(row: &dyn Row) -> Result<PayAbout, DbFault> {
    Ok(match row.text("about_kind")?.as_str() {
        "session" => PayAbout::Session(parsed(row, "about_id")?),
        "hours" => PayAbout::Hours(parsed(row, "about_id")?),
        "salary" => PayAbout::Salary(parsed(row, "about_id")?),
        "extra" => PayAbout::Extra(parsed(row, "about_id")?),
        _ => {
            return Err(DbFault::Corrupt {
                column: "about_kind",
            });
        }
    })
}

fn line(row: &dyn Row) -> Result<OwedLine, DbFault> {
    Ok(OwedLine {
        about: about(row)?,
        label: row.text("label")?,
        day: parsed(row, "day")?,
        basis: json(row, "basis_json")?,
        worth: cents(row, "worth_cents")?,
        paid_before: cents(row, "paid_before_cents")?,
        amount: cents(row, "amount_cents")?,
    })
}

impl<S: Sql> PayRepo for SqlRepos<'_, S> {
    fn agreed(
        &self,
        studio: &Id<Studio>,
        person: Option<&Id<Person>>,
    ) -> Result<Vec<Of<Agreed>>, DbFault> {
        self.0.rows(
            "SELECT * FROM pay_agreements WHERE studio_id = ?1 AND (?2 IS NULL OR person_id = ?2)
             ORDER BY person_id, from_on DESC, agreement_id DESC",
            &[studio.as_str().into(), maybe(person)],
            of(agreed),
        )
    }

    fn agree(
        &self,
        studio: &Id<Studio>,
        agreed: &Of<Agreed>,
        done: Done<'_>,
    ) -> Result<(), DbFault> {
        let Of { person, what } = agreed;
        self.0.run(
            "INSERT INTO pay_agreements (agreement_id, person_id, studio_id, service_id, terms_json,
               from_on, until_on, agreed_by, agreed_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                what.id.as_str().into(),
                person.as_str().into(),
                studio.as_str().into(),
                maybe(what.service.as_ref()),
                as_json(&what.terms)?,
                day(what.from),
                what.until.map(|until| until.to_string()).as_deref().into(),
                done.by.as_str().into(),
                at(done.at),
            ],
        )?;
        Ok(())
    }

    fn end_agreed(&self, agreement: &Id<PayAgreement>, until: Date) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE pay_agreements SET until_on = ? WHERE agreement_id = ?",
            &[day(until), agreement.as_str().into()],
        )?;
        Ok(())
    }

    fn taught(&self, asked: WorkAsked<'_>, now: Timestamp) -> Result<Vec<Of<Taught>>, DbFault> {
        let settled = now.checked_sub(TO_SET_RIGHT);
        let given = [
            asked.studio.as_str().into(),
            maybe(asked.person),
            day(asked.from),
            day(asked.until),
            at(settled.map_err(|_| DbFault::TooLarge)?),
        ];
        self.0.rows(TAUGHT, &given, of(|row| taught(row, now)))
    }

    fn who_worked(&self, studio: &Id<Studio>, since: Date) -> Result<Vec<Id<Person>>, DbFault> {
        self.0.rows(
            "SELECT t.person_id FROM sessions AS s JOIN session_staff AS t USING (session_id)
             WHERE s.studio_id = ?1 AND s.local_on >= ?2 AND t.duty = 'lead'
             UNION SELECT person_id FROM time_lines
             WHERE studio_id = ?1 AND day >= ?2 AND removed_at IS NULL
             UNION SELECT person_id FROM pay_extras
             WHERE studio_id = ?1 AND on_day >= ?2 AND removed_at IS NULL",
            &[studio.as_str().into(), day(since)],
            |row| parsed(row, "person_id"),
        )
    }

    fn extras(&self, asked: WorkAsked<'_>) -> Result<Vec<Of<Extra>>, DbFault> {
        self.0.rows(
            "SELECT * FROM pay_extras WHERE studio_id = ?1 AND (?2 IS NULL OR person_id = ?2)
               AND on_day BETWEEN ?3 AND ?4 AND removed_at IS NULL
             ORDER BY person_id, on_day, added_at, pay_extra_id",
            &[
                asked.studio.as_str().into(),
                maybe(asked.person),
                day(asked.from),
                day(asked.until),
            ],
            of(extra),
        )
    }

    fn add_extra(
        &self,
        studio: &Id<Studio>,
        extra: &Of<Extra>,
        done: Done<'_>,
    ) -> Result<(), DbFault> {
        let Of { person, what } = extra;
        self.0.run(
            "INSERT INTO pay_extras (pay_extra_id, person_id, studio_id, on_day, label, amount_cents,
               added_by, added_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                what.id.as_str().into(),
                person.as_str().into(),
                studio.as_str().into(),
                day(what.day),
                what.label.as_str().into(),
                what.amount.get().into(),
                done.by.as_str().into(),
                at(done.at),
            ],
        )?;
        Ok(())
    }

    fn extra(&self, studio: &Id<Studio>, id: &Id<PayExtra>) -> Result<Option<Of<Extra>>, DbFault> {
        let found = self.0.rows(
            "SELECT * FROM pay_extras
             WHERE pay_extra_id = ? AND studio_id = ? AND removed_at IS NULL",
            &[id.as_str().into(), studio.as_str().into()],
            of(extra),
        )?;
        Ok(first(found))
    }

    fn remove_extra(
        &self,
        studio: &Id<Studio>,
        id: &Id<PayExtra>,
        done: Done<'_>,
    ) -> Result<Option<Of<Extra>>, DbFault> {
        let found = self.extra(studio, id)?;
        self.0.run(
            "UPDATE pay_extras SET removed_by = ?, removed_at = ?
             WHERE pay_extra_id = ? AND studio_id = ? AND removed_at IS NULL",
            &[
                done.by.as_str().into(),
                at(done.at),
                id.as_str().into(),
                studio.as_str().into(),
            ],
        )?;
        Ok(found)
    }

    fn holds(&self, studio: &Id<Studio>, from: Date) -> Result<Vec<Of<String>>, DbFault> {
        self.0.rows(
            "SELECT person_id, because FROM pay_holds WHERE studio_id = ? AND from_on = ?",
            &[studio.as_str().into(), day(from)],
            of(|row| row.text("because")),
        )
    }

    fn hold(&self, key: &HoldKey, because: &str, done: Done<'_>) -> Result<(), DbFault> {
        self.0.run(
            "INSERT OR REPLACE INTO pay_holds
               (studio_id, person_id, from_on, because, held_by, held_at) VALUES (?, ?, ?, ?, ?, ?)",
            &[
                key.studio.as_str().into(),
                key.person.as_str().into(),
                day(key.from),
                because.into(),
                done.by.as_str().into(),
                at(done.at),
            ],
        )?;
        Ok(())
    }

    fn let_go(&self, key: &HoldKey) -> Result<(), DbFault> {
        self.0.run(
            "DELETE FROM pay_holds WHERE studio_id = ? AND person_id = ? AND from_on = ?",
            &[
                key.studio.as_str().into(),
                key.person.as_str().into(),
                day(key.from),
            ],
        )?;
        Ok(())
    }

    fn statements(
        &self,
        studio: &Id<Studio>,
        person: Option<&Id<Person>>,
        since: Date,
    ) -> Result<Vec<StatementRow>, DbFault> {
        self.0.rows(
            "SELECT * FROM pay_statements
             WHERE studio_id = ?1 AND (?2 IS NULL OR person_id = ?2) AND until_on >= ?3
             ORDER BY from_on, person_id",
            &[studio.as_str().into(), maybe(person), day(since)],
            statement,
        )
    }

    fn other_statements(
        &self,
        studio: &Id<Studio>,
        (from, until): (Date, Date),
    ) -> Result<Vec<StatementRow>, DbFault> {
        self.0.rows(
            "SELECT * FROM pay_statements
             WHERE studio_id = ?1 AND NOT (from_on = ?2 AND until_on = ?3)
               AND (paid_on IS NULL AND to_pay_cents > 0 OR from_on <= ?3 AND until_on >= ?2)
             ORDER BY from_on, person_id",
            &[studio.as_str().into(), day(from), day(until)],
            statement,
        )
    }

    fn statement(&self, id: &Id<PayStatement>) -> Result<Option<StatementRow>, DbFault> {
        let found = self.0.rows(
            "SELECT * FROM pay_statements WHERE statement_id = ?",
            &[id.as_str().into()],
            statement,
        )?;
        Ok(first(found))
    }

    fn statements_of(
        &self,
        person: &Id<Person>,
        before: Option<Date>,
        most: u32,
    ) -> Result<Vec<StatementRow>, DbFault> {
        self.0.rows(
            "SELECT * FROM pay_statements WHERE person_id = ?1 AND (?2 IS NULL OR until_on < ?2)
             ORDER BY until_on DESC, statement_id LIMIT ?3",
            &[
                person.as_str().into(),
                before.map(|before| before.to_string()).as_deref().into(),
                i64::from(most).into(),
            ],
            statement,
        )
    }

    fn lines(&self, statement: &Id<PayStatement>) -> Result<Vec<OwedLine>, DbFault> {
        self.0.rows(
            "SELECT * FROM pay_lines WHERE statement_id = ? ORDER BY line",
            &[statement.as_str().into()],
            line,
        )
    }

    fn paid(
        &self,
        studio: &Id<Studio>,
        person: Option<&Id<Person>>,
        since: Date,
    ) -> Result<Vec<Of<Paid>>, DbFault> {
        // Of a class that was moved, the day it was paid for last.
        self.0.rows(
            "SELECT person_id, about_kind, about_id, max(label) AS label, max(day) AS day,
               sum(amount_cents) AS amount_cents
             FROM pay_statements JOIN pay_lines USING (statement_id)
             WHERE studio_id = ?1 AND (?2 IS NULL OR person_id = ?2) AND until_on >= ?3
             GROUP BY person_id, about_kind, about_id",
            &[studio.as_str().into(), maybe(person), day(since)],
            of(|row| {
                Ok(Paid {
                    about: about(row)?,
                    label: row.text("label")?,
                    day: parsed(row, "day")?,
                    amount: cents(row, "amount_cents")?,
                })
            }),
        )
    }

    fn balances(
        &self,
        studio: &Id<Studio>,
        person: Option<&Id<Person>>,
    ) -> Result<Vec<Of<Cents>>, DbFault> {
        self.0.rows(
            "SELECT person_id, sum(total_cents - to_pay_cents) AS open_cents FROM pay_statements
             WHERE studio_id = ?1 AND (?2 IS NULL OR person_id = ?2) GROUP BY person_id",
            &[studio.as_str().into(), maybe(person)],
            of(|row| cents(row, "open_cents")),
        )
    }

    fn release(
        &self,
        statement: &StatementRow,
        lines: &[OwedLine],
        done: Done<'_>,
    ) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO pay_statements (statement_id, person_id, studio_id, from_on, until_on,
               total_cents, carried_cents, to_pay_cents, released_by, released_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                statement.id.as_str().into(),
                statement.person.as_str().into(),
                statement.studio.as_str().into(),
                day(statement.from),
                day(statement.until),
                statement.total.get().into(),
                statement.carried.get().into(),
                statement.to_pay.get().into(),
                done.by.as_str().into(),
                at(done.at),
            ],
        )?;
        for (number, line) in (1_i64..).zip(lines) {
            let (kind, about) = kept(&line.about);
            self.0.run(
                "INSERT INTO pay_lines (statement_id, line, about_kind, about_id, label, day,
                   basis_json, worth_cents, paid_before_cents, amount_cents)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                &[
                    statement.id.as_str().into(),
                    number.into(),
                    kind.into(),
                    about.as_str().into(),
                    line.label.as_str().into(),
                    day(line.day),
                    as_json(&line.basis)?,
                    line.worth.get().into(),
                    line.paid_before.get().into(),
                    line.amount.get().into(),
                ],
            )?;
        }
        Ok(())
    }

    fn set_paid(
        &self,
        statement: &Id<PayStatement>,
        paid: Option<&PayPaid>,
        by: &Id<Person>,
    ) -> Result<(), DbFault> {
        let how = paid.map(|paid| word(&paid.how)).transpose()?;
        self.0.run(
            "UPDATE pay_statements SET paid_on = ?, paid_how = ?, paid_by = ?
             WHERE statement_id = ?",
            &[
                paid.map(|paid| paid.on.to_string()).as_deref().into(),
                how.unwrap_or(SqlValue::Null),
                paid.map(|_| by.as_str()).into(),
                statement.as_str().into(),
            ],
        )?;
        Ok(())
    }
}
