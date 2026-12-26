//! What people are still to be told about their bookings, and who is to be reminded.

use jiff::Timestamp;
use openmind_core::id::{EffectRow, Id, Person};
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::news::{ComingVisit, NewsRepo, NewsRow, RemindBetween};

use super::SqlRepos;
use crate::columns::{at, chosen, first, number, parsed, time, word};

fn news(row: &dyn Row) -> Result<NewsRow, DbFault> {
    Ok(NewsRow {
        person: parsed(row, "person_id")?,
        booking: parsed(row, "booking_id")?,
        audience: chosen(row, "audience")?,
        news: chosen(row, "news")?,
    })
}

fn coming(row: &dyn Row) -> Result<ComingVisit, DbFault> {
    Ok(ComingVisit {
        booking: parsed(row, "booking_id")?,
        person: parsed(row, "person_id")?,
        merchant: parsed(row, "merchant_id")?,
        booked_at: time(row, "created_at")?,
        starts_at: time(row, "starts_at")?,
        remind_hours: number(row, "hours")?,
    })
}

impl<S: Sql> NewsRepo for SqlRepos<'_, S> {
    fn add_news(&self, row: &NewsRow, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO booking_news (person_id, booking_id, audience, news, at)
             VALUES (?, ?, ?, ?, ?)",
            &[
                row.person.as_str().into(),
                row.booking.as_str().into(),
                word(&row.audience)?,
                word(&row.news)?,
                at(now),
            ],
        )?;
        Ok(())
    }

    fn take_news(
        &self,
        person: &Id<Person>,
        effect: &Id<EffectRow>,
        since: Timestamp,
    ) -> Result<Vec<NewsRow>, DbFault> {
        self.0.run(
            "DELETE FROM booking_news WHERE person_id = ? AND at < ?",
            &[person.as_str().into(), at(since)],
        )?;
        self.0.run(
            "UPDATE booking_news SET effect_id = ? WHERE person_id = ? AND effect_id IS NULL",
            &[effect.as_str().into(), person.as_str().into()],
        )?;
        self.0.rows(
            "SELECT * FROM booking_news WHERE person_id = ? AND effect_id = ? ORDER BY news_id",
            &[person.as_str().into(), effect.as_str().into()],
            news,
        )
    }

    fn to_remind(&self, which: RemindBetween) -> Result<Vec<ComingVisit>, DbFault> {
        self.0.rows(
            "WITH visits AS (
               SELECT b.booking_id, b.person_id, b.created_at, s.starts_at, st.merchant_id,
                 coalesce(w.hours_before, st.policy_json ->> '$.booking.remind_hours', ?3) AS hours
               FROM sessions AS s
               JOIN bookings AS b ON b.session_id = s.session_id AND b.state = 'booked'
               JOIN studios AS st ON st.studio_id = s.studio_id
               JOIN merchants AS m ON m.merchant_id = st.merchant_id AND m.state = 'live'
               LEFT JOIN reminder_wishes AS w ON w.person_id = b.person_id
               WHERE s.state = 'open' AND s.ends_at > ?1
                 AND s.starts_at BETWEEN ?1 AND ?2 + 168 * 3600000)
             SELECT * FROM visits
             WHERE hours > 0 AND starts_at - hours * 3600000 BETWEEN ?1 AND ?2
               AND created_at <= starts_at - hours * 3600000 - ?5
               AND NOT EXISTS (SELECT 1 FROM effects
                 WHERE once_key = 'remind_of_visit:' || booking_id || ':' || starts_at)
             ORDER BY starts_at, booking_id LIMIT ?4",
            &[
                at(which.from),
                at(which.until),
                i64::from(which.usual_hours).into(),
                i64::from(which.most).into(),
                i64::try_from(which.just_told.as_millis())
                    .unwrap_or_default()
                    .into(),
            ],
            coming,
        )
    }

    fn reminder_wish(&self, person: &Id<Person>) -> Result<Option<u16>, DbFault> {
        let found = self.0.rows(
            "SELECT hours_before FROM reminder_wishes WHERE person_id = ?",
            &[person.as_str().into()],
            |row| number(row, "hours_before"),
        )?;
        Ok(first(found))
    }

    fn set_reminder_wish(&self, person: &Id<Person>, hours: Option<u16>) -> Result<(), DbFault> {
        let person = person.as_str();
        match hours {
            None => self.0.run(
                "DELETE FROM reminder_wishes WHERE person_id = ?",
                &[person.into()],
            )?,
            Some(hours) => self.0.run(
                "INSERT INTO reminder_wishes (person_id, hours_before) VALUES (?, ?)
                 ON CONFLICT (person_id) DO UPDATE SET hours_before = excluded.hours_before",
                &[person.into(), i64::from(hours).into()],
            )?,
        };
        Ok(())
    }
}
