//! Emails that send themselves.

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::auto_email::{AutoOffer, ClientFacts, Had, LastPass, Visits};
use openmind_core::campaign::DeliveryState;
use openmind_core::consent::ConsentState;
use openmind_core::id::{AutoEmail, Id, Person};
use openmind_ports::database::{DbFault, Row, Sql, SqlValue};
use openmind_ports::repos::Saved;
use openmind_ports::repos::auto_emails::{
    AmongClients, AnswerRow, AnsweredAuto, AutoEmailRepo, AutoEmailRow, AutoEmailToOne, Near,
    NearClient, Promise, SentAuto,
};

use super::SqlRepos;
use super::passes_left::usable_passes;
use crate::columns::{
    as_json, at, chosen, first, json, maybe_parsed, maybe_time, number, parsed, saved, time, word,
};

/// Clients with what decides about these emails.
/// ?1: the merchant. ?2: now. ?3: the first day that counts as lately. ?4: the earliest last day of a
/// pass that is not over. ?5: one person. ?6 and ?7: the days between which a first visit was. ?8 and
/// ?9: the same for the last visit, ?10 and ?11 for the end of the last pass. ?12: the fewest visits
/// lately.
///
/// Someone who booked and was not checked in counts as here, or they would be missed too early. Only
/// for the first visit, which is thanked for, it must be sure: a day after the class nobody marks
/// them as missing any more. Whoever the import brought over is no new client.
///
/// Visits count at all studios of the company, and only the entity where someone was last writes
/// about them. Whoever shares an address with someone who said no has said nothing else, or no too.
///
/// `$whose` picks those worth a look, from the table `$some` if it is not one person. Without it the
/// database would read all bookings there ever were, for an answer about a few people. `$of_those`
/// leaves out who has no pass that ends in time, before their visits are read.
macro_rules! clients {
    ($some:literal, $whose:literal, $of_those:literal, $which:literal) => {
        concat!(
            "WITH places AS (SELECT studio_id FROM studios WHERE merchant_id = ?1), ",
            $some,
            usable_passes!("?1", "?4", "('active', 'paused',
               iif(?4 < date(?2 / 1000, 'unixepoch', '-1 day'), 'expired', 'active'))", $whose),
            ", members AS (
               SELECT person_id FROM memberships
               WHERE merchant_id = ?1 AND state IN ('active', 'frozen', 'past_due', 'ending') AND ",
            $whose,
            "), last_pass AS (
               SELECT person_id, entitlement_id, begins_on, uses_left, max(ends_on) AS ends_on
               FROM usable WHERE person_id NOT IN members
               GROUP BY person_id HAVING count(*) = count(ends_on)
             ), visits AS (
               SELECT person_id, s.studio_id, b.state, s.starts_at, s.local_on AS on_day,
                 b.state = 'attended' OR s.ends_at <= ?2 - 86400000 AS is_sure
               FROM bookings AS b JOIN sessions AS s USING (session_id)
               WHERE s.state <> 'cancelled' AND ",
            $of_those,
            " UNION ALL
               SELECT person_id, i.studio_id, 'attended', unixepoch(p.on_day) * 1000, p.on_day, 1
               FROM past_visits AS p JOIN imports AS i USING (import_id)
               WHERE p.outcome IN ('attended', 'unknown') AND ",
            $of_those,
            "), over AS (
               SELECT * FROM visits WHERE state IN ('booked', 'attended') AND starts_at <= ?2
             ), latest AS (
               SELECT person_id, max(starts_at) AS starts_at FROM over GROUP BY person_id
             ), here AS (
               SELECT person_id, studio_id, max(starts_at) AS starts_at FROM over
               WHERE studio_id IN places GROUP BY person_id
             ), came AS (
               SELECT person_id, iif(person_id IN (
                   SELECT r.our_id FROM import_rows AS r JOIN imports AS i USING (import_id)
                   WHERE r.part = 'people' AND r.our_id = person_id AND i.state <> 'undone'),
                 NULL, min(on_day) FILTER (WHERE is_sure)) AS first_on,
                 max(on_day) AS last_on, count(*) FILTER (WHERE on_day >= ?3) AS lately
               FROM over
               WHERE person_id IN (SELECT person_id FROM here JOIN latest USING (person_id, starts_at))
               GROUP BY person_id
             ), refused AS (
               SELECT other.person_id FROM consents AS no
               JOIN contact_points AS theirs ON theirs.person_id = no.person_id
               JOIN contact_points AS other ON other.kind = 'email' AND other.value = theirs.value
               WHERE no.channel = 'email' AND no.purpose = 'marketing' AND no.state = 'refused'
                 AND theirs.kind = 'email' AND theirs.contact_point_id = (
                   SELECT contact_point_id FROM contact_points AS chosen
                   WHERE chosen.person_id = no.person_id AND chosen.kind = 'email'
                   ORDER BY is_primary DESC, sign_in DESC LIMIT 1)
             )
             SELECT p.person_id, came.first_on, came.last_on, coalesce(came.lately, 0) AS lately,
               coalesce(here.studio_id, iif(p.home_studio_id IN places, p.home_studio_id, NULL),
                 (SELECT min(studio_id) FROM places)) AS studio_id,
               l.entitlement_id, l.begins_on, l.ends_on, l.uses_left,
               p.person_id IN (SELECT person_id FROM visits WHERE starts_at > ?2
                 AND state IN ('booked', 'held', 'offered', 'waitlisted')) AS comes_again,
               coalesce((SELECT said.state FROM consents AS said
                 WHERE said.person_id = p.person_id AND said.channel = 'email'
                   AND said.purpose = 'marketing'),
                 iif(p.person_id IN refused, 'refused', 'unknown')) AS said,
               EXISTS (SELECT 1 FROM message_wishes AS wish
                 WHERE wish.person_id = p.person_id AND wish.what = 'no_we_miss_you') AS is_paused,
               coalesce((SELECT c.value NOT IN (SELECT address FROM returned_mail)
                 FROM contact_points AS c WHERE c.person_id = p.person_id AND c.kind = 'email'
                 ORDER BY c.is_primary DESC, c.sign_in DESC LIMIT 1), 0) AS has_mailbox
             FROM people AS p LEFT JOIN came USING (person_id)
             LEFT JOIN here USING (person_id)
             LEFT JOIN last_pass AS l USING (person_id)
             WHERE p.state = 'active' AND ",
            $which,
            " ORDER BY p.person_id"
        )
    };
}

/// Whoever came first, or last, between two days also came between them, and that is quick to find.
/// Passes that are over are read only to look back.
const NEAR: &str = clients!(
    "everywhere AS (SELECT studio_id FROM studios), lately AS (
       SELECT person_id FROM (
         SELECT person_id FROM sessions JOIN bookings USING (session_id)
         WHERE ?12 IS NOT NULL AND studio_id IN everywhere AND local_on >= ?3 AND starts_at <= ?2
         UNION ALL
         SELECT person_id FROM past_visits WHERE ?12 IS NOT NULL AND on_day >= ?3)
       GROUP BY person_id HAVING count(*) >= ?12
     ), days AS (SELECT ?6 AS earliest, ?7 AS latest UNION SELECT ?8, ?9),
     came_then AS MATERIALIZED (
       SELECT person_id FROM lately
       UNION SELECT person_id FROM days CROSS JOIN sessions
         ON studio_id IN everywhere AND local_on BETWEEN earliest AND latest
         JOIN bookings USING (session_id)
       UNION SELECT person_id FROM past_visits
       WHERE on_day BETWEEN ?6 AND ?7 OR on_day BETWEEN ?8 AND ?9
     ), some AS MATERIALIZED (
       SELECT person_id FROM came_then
       UNION SELECT person_id FROM entitlements
       WHERE ?10 IS NOT NULL AND merchant_id = ?1
         AND (starts_on IS NULL OR expires_on BETWEEN ?10 AND ?11)
         AND state IN ('active', iif(?4 < date(?2 / 1000, 'unixepoch', '-1 day'), 'expired', 'active'))
     ), ",
    "person_id IN some",
    "person_id IN (SELECT person_id FROM came_then
       UNION SELECT person_id FROM last_pass WHERE ends_on BETWEEN ?10 AND ?11)",
    "p.person_id IN some AND (came.first_on BETWEEN ?6 AND ?7 OR came.last_on BETWEEN ?8 AND ?9
       OR l.ends_on BETWEEN ?10 AND ?11 OR came.lately >= ?12)"
);
const ONE: &str = clients!("", "person_id = ?5", "person_id = ?5", "p.person_id = ?5");

fn day(day: Date) -> SqlValue {
    day.to_string().as_str().into()
}

fn asked(among: AmongClients<'_>, person: Option<&Id<Person>>) -> Vec<SqlValue> {
    vec![
        among.merchant.as_str().into(),
        at(among.now),
        day(among.lately_from),
        day(among.passes_from),
        person.map(Id::as_str).into(),
    ]
}

fn visits(row: &dyn Row) -> Result<Option<Visits>, DbFault> {
    let first_on = maybe_parsed(row, "first_on")?;
    let last_on = maybe_parsed(row, "last_on")?;
    let lately = number(row, "lately")?;
    Ok(last_on.map(|last_on| Visits {
        first_on,
        last_on,
        lately,
    }))
}

fn last_pass(row: &dyn Row) -> Result<Option<LastPass>, DbFault> {
    let days = maybe_parsed(row, "begins_on")?.zip(maybe_parsed(row, "ends_on")?);
    let Some((pass, (begins_on, ends_on))) = maybe_parsed(row, "entitlement_id")?.zip(days) else {
        return Ok(None);
    };
    let left = row.maybe_int("uses_left")?.map(u32::try_from).transpose();
    Ok(Some(LastPass {
        pass,
        begins_on,
        ends_on,
        visits_left: left.map_err(|_| DbFault::Corrupt { column: "uses" })?,
    }))
}

fn client(row: &dyn Row) -> Result<NearClient, DbFault> {
    Ok(NearClient {
        person: parsed(row, "person_id")?,
        studio: maybe_parsed(row, "studio_id")?,
        facts: ClientFacts {
            visits: visits(row)?,
            comes_again: row.int("comes_again")? != 0,
            pass: last_pass(row)?,
            said: chosen::<ConsentState>(row, "said")?,
            no_we_miss_you: row.int("is_paused")? != 0,
        },
        has_mailbox: row.int("has_mailbox")? != 0,
    })
}

fn offer(row: &dyn Row) -> Result<Option<AutoOffer>, DbFault> {
    let gift = maybe_parsed(row, "product_id")?;
    let days = row.maybe_int("more_days")?.map(u16::try_from).transpose();
    let days = days.map_err(|_| DbFault::Corrupt {
        column: "more_days",
    })?;
    let gift = gift.map(|product_id| AutoOffer::FreeClass { product_id });
    Ok(gift.or_else(|| days.map(|days| AutoOffer::MoreDays { days })))
}

/// Its two columns.
fn offered(offer: Option<&AutoOffer>) -> [SqlValue; 2] {
    match offer {
        Some(AutoOffer::FreeClass { product_id }) => [product_id.as_str().into(), SqlValue::Null],
        Some(AutoOffer::MoreDays { days }) => [SqlValue::Null, i64::from(*days).into()],
        None => [SqlValue::Null, SqlValue::Null],
    }
}

fn setting(row: &dyn Row) -> Result<AutoEmailRow, DbFault> {
    Ok(AutoEmailRow {
        studio: parsed(row, "studio_id")?,
        occasion: chosen(row, "occasion")?,
        is_on: row.int("is_on")? != 0,
        number: number(row, "number")?,
        link: row.maybe_text("link")?,
        letters: json(row, "letters_json")?,
        pictures: json(row, "pictures_json")?,
        offer: offer(row)?,
        origin: row.maybe_text("origin")?,
        approved_by: maybe_parsed(row, "approved_by")?,
        version: number(row, "version")?,
    })
}

fn to_one(row: &dyn Row) -> Result<AutoEmailToOne, DbFault> {
    Ok(AutoEmailToOne {
        id: parsed(row, "auto_email_id")?,
        studio: parsed(row, "studio_id")?,
        person: parsed(row, "person_id")?,
        occasion: chosen(row, "occasion")?,
        pass: maybe_parsed(row, "entitlement_id")?,
        state: chosen(row, "state")?,
        on: parsed(row, "on_day")?,
        first_sent_at: maybe_time(row, "first_sent_at")?,
    })
}

impl<S: Sql> SqlRepos<'_, S> {
    fn set_offer(&self, row: &AutoEmailRow) -> Result<(), DbFault> {
        let (studio, occasion) = (row.studio.as_str(), word(&row.occasion)?);
        let gone = "DELETE FROM auto_email_offers WHERE studio_id = ? AND occasion = ?";
        self.0.run(gone, &[studio.into(), occasion.clone()])?;
        if row.offer.is_some() {
            let [product, days] = offered(row.offer.as_ref());
            let sql = "INSERT INTO auto_email_offers (studio_id, occasion, product_id, more_days)
                       VALUES (?, ?, ?, ?)";
            self.0.run(sql, &[studio.into(), occasion, product, days])?;
        }
        Ok(())
    }

    fn set_auto_email_pictures(&self, row: &AutoEmailRow) -> Result<(), DbFault> {
        let (studio, occasion) = (row.studio.as_str(), word(&row.occasion)?);
        let gone = "DELETE FROM auto_email_pictures WHERE studio_id = ? AND occasion = ?";
        self.0.run(gone, &[studio.into(), occasion.clone()])?;
        let sql = "INSERT INTO auto_email_pictures (studio_id, occasion, place, media_item_id)
                   SELECT ?, ?, CAST(key AS INTEGER) + 1, value FROM json_each(?)";
        self.0
            .run(sql, &[studio.into(), occasion, as_json(&row.pictures)?])?;
        Ok(())
    }
}

impl<S: Sql> AutoEmailRepo for SqlRepos<'_, S> {
    fn settings(&self) -> Result<Vec<AutoEmailRow>, DbFault> {
        let sql = "SELECT auto_emails.*, auto_email_offers.product_id, auto_email_offers.more_days,
             (SELECT json_group_array(media_item_id) FROM (
               SELECT media_item_id FROM auto_email_pictures
               WHERE studio_id = auto_emails.studio_id AND occasion = auto_emails.occasion
               ORDER BY place)) AS pictures_json
           FROM auto_emails LEFT JOIN auto_email_offers USING (studio_id, occasion)
           ORDER BY studio_id, occasion";
        self.0.rows(sql, &[], setting)
    }

    fn set(&self, row: &AutoEmailRow) -> Result<Saved, DbFault> {
        let changed = self.0.run(
            "INSERT INTO auto_emails (studio_id, occasion, is_on, number, link, letters_json, origin,
               approved_by, version)
             SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 1
             WHERE ?9 = 0 OR EXISTS (
               SELECT 1 FROM auto_emails WHERE studio_id = ?1 AND occasion = ?2)
             ON CONFLICT (studio_id, occasion) DO UPDATE SET is_on = excluded.is_on,
               number = excluded.number, link = excluded.link, letters_json = excluded.letters_json,
               origin = excluded.origin, approved_by = excluded.approved_by, version = version + 1
             WHERE version = ?9",
            &[
                row.studio.as_str().into(),
                word(&row.occasion)?,
                i64::from(row.is_on).into(),
                i64::from(row.number).into(),
                row.link.as_deref().into(),
                as_json(&row.letters)?,
                row.origin.as_deref().into(),
                row.approved_by.as_ref().map(Id::as_str).into(),
                i64::from(row.version).into(),
            ],
        )?;
        let saved = saved(changed);
        if saved == Saved::Yes {
            self.set_offer(row)?;
            self.set_auto_email_pictures(row)?;
        }
        Ok(saved)
    }

    fn sent(&self, since: Timestamp) -> Result<Vec<SentAuto>, DbFault> {
        self.0.rows(
            "SELECT studio_id, occasion, count(*) AS n FROM auto_email_people
             WHERE state = 'sent' AND settled_at >= ? GROUP BY studio_id, occasion",
            &[at(since)],
            |row| {
                Ok(SentAuto {
                    studio: parsed(row, "studio_id")?,
                    occasion: chosen(row, "occasion")?,
                    count: number(row, "n")?,
                })
            },
        )
    }

    fn near(&self, among: AmongClients<'_>, near: Near) -> Result<Vec<NearClient>, DbFault> {
        let mut values = asked(among, None);
        for days in [near.first, near.last, near.pass_ends] {
            values.push(days.map_or(SqlValue::Null, |(from, _)| day(from)));
            values.push(days.map_or(SqlValue::Null, |(_, until)| day(until)));
        }
        values.push(near.visits.map(i64::from).into());
        self.0.rows(NEAR, &values, client)
    }

    fn client(
        &self,
        among: AmongClients<'_>,
        person: &Id<Person>,
    ) -> Result<Option<NearClient>, DbFault> {
        Ok(first(self.0.rows(
            ONE,
            &asked(among, Some(person)),
            client,
        )?))
    }

    fn had(&self, person: &Id<Person>, but: Option<&Id<AutoEmail>>) -> Result<Vec<Had>, DbFault> {
        self.0.rows(
            "SELECT occasion, entitlement_id, on_day FROM auto_email_people
             WHERE person_id = ? AND auto_email_id IS NOT ?",
            &[person.as_str().into(), but.map(Id::as_str).into()],
            |row| {
                Ok(Had {
                    occasion: chosen(row, "occasion")?,
                    pass: maybe_parsed(row, "entitlement_id")?,
                    on: parsed(row, "on_day")?,
                })
            },
        )
    }

    fn add(&self, one: &AutoEmailToOne, once_key: &str, now: Timestamp) -> Result<bool, DbFault> {
        let added = self.0.run(
            "INSERT OR IGNORE INTO auto_email_people (auto_email_id, studio_id, person_id, occasion,
               entitlement_id, once_key, state, on_day, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                one.id.as_str().into(),
                one.studio.as_str().into(),
                one.person.as_str().into(),
                word(&one.occasion)?,
                one.pass.as_ref().map(Id::as_str).into(),
                once_key.into(),
                word(&one.state)?,
                day(one.on),
                at(now),
            ],
        )?;
        Ok(added > 0)
    }

    fn get(&self, id: &Id<AutoEmail>) -> Result<Option<AutoEmailToOne>, DbFault> {
        let sql = "SELECT * FROM auto_email_people WHERE auto_email_id = ?";
        Ok(first(self.0.rows(sql, &[id.as_str().into()], to_one)?))
    }

    fn hand_over(
        &self,
        id: &Id<AutoEmail>,
        offer: Option<&AutoOffer>,
        now: Timestamp,
    ) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE auto_email_people
             SET state = 'sending', first_sent_at = coalesce(first_sent_at, ?)
             WHERE auto_email_id = ?",
            &[at(now), id.as_str().into()],
        )?;
        if offer.is_some() {
            let [product, days] = offered(offer);
            let sql =
                "INSERT OR IGNORE INTO auto_email_promises (auto_email_id, product_id, more_days)
                       VALUES (?, ?, ?)";
            self.0.run(sql, &[id.as_str().into(), product, days])?;
        }
        Ok(())
    }

    fn failed_in_a_row(&self, since: Timestamp) -> Result<u32, DbFault> {
        let found = self.0.rows(
            "SELECT count(*) AS n FROM auto_email_people
             WHERE state = 'failed' AND settled_at >= ?1 AND settled_at > coalesce(
               (SELECT max(settled_at) FROM auto_email_people WHERE state = 'sent'), 0)",
            &[at(since)],
            |row| number(row, "n"),
        )?;
        Ok(first(found).unwrap_or_default())
    }

    fn take_back(&self, id: &Id<AutoEmail>) -> Result<(), DbFault> {
        let gone = "DELETE FROM auto_email_promises WHERE auto_email_id = ?";
        self.0.run(gone, &[id.as_str().into()])?;
        self.0.run(
            "UPDATE auto_email_people SET state = 'queued', first_sent_at = NULL
             WHERE auto_email_id = ? AND state = 'sending'",
            &[id.as_str().into()],
        )?;
        Ok(())
    }

    fn settle(
        &self,
        id: &Id<AutoEmail>,
        state: DeliveryState,
        now: Timestamp,
    ) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE auto_email_people SET state = ?, settled_at = ? WHERE auto_email_id = ?",
            &[word(&state)?, at(now), id.as_str().into()],
        )?;
        Ok(())
    }

    fn drop_it(&self, id: &Id<AutoEmail>) -> Result<(), DbFault> {
        for sql in [
            "DELETE FROM auto_email_promises WHERE auto_email_id = ?",
            "DELETE FROM auto_email_people WHERE auto_email_id = ?",
        ] {
            self.0.run(sql, &[id.as_str().into()])?;
        }
        Ok(())
    }

    fn promise(&self, one: &AutoEmailToOne) -> Result<Option<Promise>, DbFault> {
        let found = self.0.rows(
            "SELECT product_id, more_days, taken_at IS NOT NULL AS is_taken
             FROM auto_email_promises WHERE auto_email_id = ?",
            &[one.id.as_str().into()],
            |row| {
                let is_taken = row.int("is_taken")? != 0;
                Ok(offer(row)?.map(|offer| Promise { offer, is_taken }))
            },
        )?;
        let Some(promise) = first(found).flatten() else {
            return Ok(None);
        };
        let is_taken = promise.is_taken || self.has_more_time(one)?;
        Ok(Some(Promise {
            is_taken,
            ..promise
        }))
    }

    fn has_more_time(&self, one: &AutoEmailToOne) -> Result<bool, DbFault> {
        let found = self.0.rows(
            "SELECT 1 FROM auto_email_people JOIN auto_email_promises USING (auto_email_id)
             WHERE person_id = ? AND entitlement_id = ? AND taken_at IS NOT NULL",
            &[
                one.person.as_str().into(),
                one.pass.as_ref().map(Id::as_str).into(),
            ],
            |_| Ok(()),
        )?;
        Ok(!found.is_empty())
    }

    fn take(&self, id: &Id<AutoEmail>, now: Timestamp) -> Result<(), DbFault> {
        let sql = "UPDATE auto_email_promises SET taken_at = ? WHERE auto_email_id = ?";
        self.0.run(sql, &[at(now), id.as_str().into()])?;
        Ok(())
    }

    fn answer(
        &self,
        id: &Id<AutoEmail>,
        answer: &str,
        note: Option<&str>,
        now: Timestamp,
    ) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO auto_email_answers (auto_email_id, answer, note, at) VALUES (?, ?, ?, ?)
             ON CONFLICT (auto_email_id) DO UPDATE
             SET answer = excluded.answer, note = excluded.note, at = excluded.at",
            &[id.as_str().into(), answer.into(), note.into(), at(now)],
        )?;
        Ok(())
    }

    fn is_answered(&self, id: &Id<AutoEmail>) -> Result<bool, DbFault> {
        let sql = "SELECT 1 FROM auto_email_answers WHERE auto_email_id = ?";
        let found = self.0.rows(sql, &[id.as_str().into()], |_| Ok(()))?;
        Ok(!found.is_empty())
    }

    fn answers_of(&self, person: &Id<Person>) -> Result<Vec<AnswerRow>, DbFault> {
        self.0.rows(
            "SELECT occasion, answer, note, a.at
             FROM auto_email_people JOIN auto_email_answers AS a USING (auto_email_id)
             WHERE person_id = ? ORDER BY a.at DESC",
            &[person.as_str().into()],
            |row| {
                Ok(AnswerRow {
                    occasion: chosen(row, "occasion")?,
                    answer: row.text("answer")?,
                    note: row.maybe_text("note")?,
                    at: time(row, "at")?,
                })
            },
        )
    }

    fn answered(&self, since: Timestamp) -> Result<Vec<AnsweredAuto>, DbFault> {
        self.0.rows(
            "SELECT studio_id, occasion, answer, count(*) AS n FROM (
               SELECT auto_email_id, answer FROM auto_email_answers WHERE at >= ?1
               UNION ALL SELECT auto_email_id, NULL FROM auto_email_promises WHERE taken_at >= ?1
             ) JOIN auto_email_people USING (auto_email_id)
             GROUP BY studio_id, occasion, answer ORDER BY n DESC, answer",
            &[at(since)],
            |row| {
                Ok(AnsweredAuto {
                    studio: parsed(row, "studio_id")?,
                    occasion: chosen(row, "occasion")?,
                    answer: row.maybe_text("answer")?,
                    count: number(row, "n")?,
                })
            },
        )
    }

    fn pause_we_miss_you(&self, person: &Id<Person>, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT OR IGNORE INTO message_wishes (person_id, what, set_by, at)
             VALUES (?1, 'no_we_miss_you', ?1, ?2)",
            &[person.as_str().into(), at(now)],
        )?;
        Ok(())
    }

    fn end_pause(&self, person: &Id<Person>) -> Result<(), DbFault> {
        let sql = "DELETE FROM message_wishes WHERE person_id = ? AND what = 'no_we_miss_you'";
        self.0.run(sql, &[person.as_str().into()])?;
        Ok(())
    }

    fn is_paused(&self, person: &Id<Person>) -> Result<bool, DbFault> {
        let sql = "SELECT 1 FROM message_wishes WHERE person_id = ? AND what = 'no_we_miss_you'";
        let found = self.0.rows(sql, &[person.as_str().into()], |_| Ok(()))?;
        Ok(!found.is_empty())
    }
}
