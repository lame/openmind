//! Webinars and meetings, and who signed up.

use jiff::Timestamp;
use openmind_core::contact::Email;
use openmind_core::id::{Id, LiveEvent, LiveGuest, Person, Studio};
use openmind_core::online::LiveTimes;
use openmind_ports::database::{DbFault, Row, Sql, SqlValue};
use openmind_ports::repos::Saved;
use openmind_ports::repos::online::{LiveEventRow, LiveGuestRow, LiveRepo, NewsYes, RoomRef};

use super::SqlRepos;
use crate::columns::{
    as_json, at, chosen, first, json, maybe_at, maybe_json, maybe_number, maybe_parsed, maybe_time,
    number, parsed, saved, time, word,
};

fn event(row: &dyn Row) -> Result<LiveEventRow, DbFault> {
    let entries: u32 = number(row, "hour_entries")?;
    let room = row
        .maybe_text("place_ref")?
        .zip(row.maybe_text("room_ref")?);
    Ok(LiveEventRow {
        id: parsed(row, "live_event_id")?,
        studio: parsed(row, "studio_id")?,
        kind: chosen(row, "kind")?,
        copy: json(row, "copy_json")?,
        language: parsed(row, "language")?,
        times: LiveTimes {
            starts_at: time(row, "starts_at")?,
            ends_at: time(row, "ends_at")?,
            is_at_once: row.int("at_once")? == 1,
        },
        seats: maybe_number(row, "seats")?,
        host: maybe_parsed(row, "host_id")?,
        elsewhere: row.maybe_text("elsewhere")?,
        gift: maybe_json(row, "gift_json")?,
        origin: row.text("origin")?,
        made_by: parsed(row, "made_by")?,
        stopped_at: maybe_time(row, "stopped_at")?,
        room: room.map(|(place, room)| RoomRef { place, room }),
        host_seen_at: maybe_time(row, "host_seen_at")?,
        guest_seen_at: maybe_time(row, "guest_seen_at")?,
        closed_at: maybe_time(row, "closed_at")?,
        counted_at: maybe_time(row, "counted_at")?,
        entries: maybe_time(row, "hour_from")?.map(|from| (from, entries)),
        invites: number(row, "invites")?,
        troubles: json(row, "troubles_json")?,
        totals: maybe_json(row, "totals_json")?,
        forgotten_at: maybe_time(row, "forgotten_at")?,
        created_at: time(row, "created_at")?,
        version: number(row, "version")?,
    })
}

fn guest(row: &dyn Row) -> Result<LiveGuestRow, DbFault> {
    let news = maybe_time(row, "news_at")?.zip(row.maybe_text("news_words")?);
    let claim = match maybe_time(row, "claimed_at")? {
        Some(at) => Some((chosen(row, "claim")?, at)),
        None => None,
    };
    Ok(LiveGuestRow {
        id: parsed(row, "live_guest_id")?,
        event: parsed(row, "live_event_id")?,
        person: maybe_parsed(row, "person_id")?,
        given_name: row.text("given_name")?,
        family_name: row.text("family_name")?,
        email: parsed(row, "email")?,
        language: parsed(row, "language")?,
        news: news.map(|(at, words)| NewsYes { at, words }),
        signed_up_at: time(row, "signed_up_at")?,
        link_sent_at: time(row, "link_sent_at")?,
        links_sent: number(row, "links_sent")?,
        stopped_at: maybe_time(row, "stopped_at")?,
        opened_at: maybe_time(row, "opened_at")?,
        minutes: maybe_number(row, "minutes")?,
        claim,
    })
}

fn maybe_as_json<T: serde::Serialize>(value: Option<&T>) -> Result<SqlValue, DbFault> {
    value.map_or(Ok(SqlValue::Null), as_json)
}

/// What people wrote, in the order of the two statements that keep it.
fn written(row: &LiveEventRow) -> Result<[SqlValue; 9], DbFault> {
    Ok([
        as_json(&row.copy)?,
        row.language.as_str().into(),
        at(row.times.starts_at),
        at(row.times.ends_at),
        row.seats.map(i64::from).into(),
        row.host.as_ref().map(Id::as_str).into(),
        row.elsewhere.as_deref().into(),
        maybe_as_json(row.gift.as_ref())?,
        row.origin.as_str().into(),
    ])
}

impl<S: Sql> LiveRepo for SqlRepos<'_, S> {
    fn event(&self, id: &Id<LiveEvent>) -> Result<Option<LiveEventRow>, DbFault> {
        let found = self.0.rows(
            "SELECT * FROM live_events WHERE live_event_id = ?",
            &[id.as_str().into()],
            event,
        )?;
        Ok(first(found))
    }

    fn events(&self, studio: &Id<Studio>, most: u32) -> Result<Vec<LiveEventRow>, DbFault> {
        self.0.rows(
            "SELECT * FROM live_events WHERE studio_id = ?
             ORDER BY starts_at DESC, live_event_id DESC LIMIT ?",
            &[studio.as_str().into(), i64::from(most).into()],
            event,
        )
    }

    fn webinars_to_come(&self, now: Timestamp) -> Result<Vec<LiveEventRow>, DbFault> {
        self.0.rows(
            "SELECT e.* FROM live_events AS e JOIN studios AS s USING (studio_id)
             WHERE e.kind = 'webinar' AND e.stopped_at IS NULL AND e.ends_at > ?
               AND s.state = 'open'
             ORDER BY e.starts_at, e.live_event_id",
            &[at(now)],
            event,
        )
    }

    fn add_event(&self, row: &LiveEventRow) -> Result<(), DbFault> {
        let mut values = Vec::from(written(row)?);
        values.extend([
            row.id.as_str().into(),
            row.studio.as_str().into(),
            word(&row.kind)?,
            i64::from(row.times.is_at_once).into(),
            row.made_by.as_str().into(),
            at(row.created_at),
        ]);
        self.0.run(
            "INSERT INTO live_events (copy_json, language, starts_at, ends_at, seats, host_id,
               elsewhere, gift_json, origin, live_event_id, studio_id, kind, at_once, made_by,
               created_at, version)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 1)",
            &values,
        )?;
        Ok(())
    }

    fn change_event(&self, row: &LiveEventRow) -> Result<Saved, DbFault> {
        let mut values = Vec::from(written(row)?);
        values.extend([row.id.as_str().into(), i64::from(row.version).into()]);
        let changed = self.0.run(
            "UPDATE live_events SET copy_json = ?, language = ?, starts_at = ?, ends_at = ?,
               seats = ?, host_id = ?, elsewhere = ?, gift_json = ?, origin = ?,
               version = version + 1
             WHERE live_event_id = ? AND version = ?",
            &values,
        )?;
        Ok(saved(changed))
    }

    fn note_event(&self, row: &LiveEventRow) -> Result<(), DbFault> {
        let entries = row.entries.map(|(from, count)| (at(from), count));
        let (hour_from, hour_entries) = entries.unwrap_or((SqlValue::Null, 0));
        self.0.run(
            "UPDATE live_events SET stopped_at = ?, place_ref = ?, room_ref = ?, host_seen_at = ?,
               guest_seen_at = ?, closed_at = ?, counted_at = ?, hour_from = ?, hour_entries = ?, invites = ?,
               troubles_json = ?, totals_json = ?, forgotten_at = ?
             WHERE live_event_id = ?",
            &[
                maybe_at(row.stopped_at),
                row.room.as_ref().map(|room| room.place.as_str()).into(),
                row.room.as_ref().map(|room| room.room.as_str()).into(),
                maybe_at(row.host_seen_at),
                maybe_at(row.guest_seen_at),
                maybe_at(row.closed_at),
                maybe_at(row.counted_at),
                hour_from,
                i64::from(hour_entries).into(),
                i64::from(row.invites).into(),
                as_json(&row.troubles)?,
                maybe_as_json(row.totals.as_ref())?,
                maybe_at(row.forgotten_at),
                row.id.as_str().into(),
            ],
        )?;
        Ok(())
    }

    fn guest(&self, id: &Id<LiveGuest>) -> Result<Option<LiveGuestRow>, DbFault> {
        let found = self.0.rows(
            "SELECT * FROM live_guests WHERE live_guest_id = ?",
            &[id.as_str().into()],
            guest,
        )?;
        Ok(first(found))
    }

    fn guest_at(
        &self,
        event: &Id<LiveEvent>,
        email: &Email,
    ) -> Result<Option<LiveGuestRow>, DbFault> {
        let found = self.0.rows(
            "SELECT * FROM live_guests WHERE live_event_id = ? AND email = ?",
            &[event.as_str().into(), email.as_str().into()],
            guest,
        )?;
        Ok(first(found))
    }

    fn guests(&self, event: &Id<LiveEvent>) -> Result<Vec<LiveGuestRow>, DbFault> {
        self.0.rows(
            "SELECT * FROM live_guests WHERE live_event_id = ? ORDER BY signed_up_at, live_guest_id",
            &[event.as_str().into()],
            guest,
        )
    }

    fn seats_taken(&self, event: &Id<LiveEvent>) -> Result<u32, DbFault> {
        let found = self.0.rows(
            "SELECT count(*) AS n FROM live_guests WHERE live_event_id = ? AND stopped_at IS NULL",
            &[event.as_str().into()],
            |row| number(row, "n"),
        )?;
        Ok(first(found).unwrap_or(0))
    }

    fn keep_guest(&self, row: &LiveGuestRow) -> Result<(), DbFault> {
        let (news_at, news_words) = row
            .news
            .as_ref()
            .map(|yes| (yes.at, yes.words.as_str()))
            .unzip();
        let (claim, claimed_at) = row.claim.unzip();
        self.0.run(
            "INSERT INTO live_guests (live_guest_id, live_event_id, person_id, given_name,
               family_name, email, language, news_at, news_words, signed_up_at, link_sent_at,
               links_sent, stopped_at, opened_at, minutes, claim, claimed_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT (live_guest_id) DO UPDATE SET person_id = excluded.person_id,
               given_name = excluded.given_name, family_name = excluded.family_name,
               language = excluded.language, news_at = excluded.news_at,
               news_words = excluded.news_words, link_sent_at = excluded.link_sent_at,
               links_sent = excluded.links_sent,
               stopped_at = excluded.stopped_at, opened_at = excluded.opened_at,
               minutes = excluded.minutes, claim = excluded.claim,
               claimed_at = excluded.claimed_at",
            &[
                row.id.as_str().into(),
                row.event.as_str().into(),
                row.person.as_ref().map(Id::as_str).into(),
                row.given_name.as_str().into(),
                row.family_name.as_str().into(),
                row.email.as_str().into(),
                row.language.as_str().into(),
                maybe_at(news_at),
                news_words.into(),
                at(row.signed_up_at),
                at(row.link_sent_at),
                i64::from(row.links_sent).into(),
                maybe_at(row.stopped_at),
                maybe_at(row.opened_at),
                row.minutes.map(i64::from).into(),
                claim.as_ref().map_or(Ok(SqlValue::Null), word)?,
                maybe_at(claimed_at),
            ],
        )?;
        Ok(())
    }

    fn forget_guests(&self, event: &Id<LiveEvent>) -> Result<(), DbFault> {
        self.0.run(
            "DELETE FROM live_guests WHERE live_event_id = ?",
            &[event.as_str().into()],
        )?;
        Ok(())
    }

    fn had_gift(&self, person: &Id<Person>, mailbox_hash: &str) -> Result<bool, DbFault> {
        let found = self.0.rows(
            "SELECT 1 AS had FROM live_gifts WHERE person_id = ? OR mailbox_hash = ?",
            &[person.as_str().into(), mailbox_hash.into()],
            |row| row.int("had"),
        )?;
        Ok(first(found).is_some())
    }

    fn note_gift(
        &self,
        person: &Id<Person>,
        mailbox_hash: &str,
        given_at: Timestamp,
    ) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO live_gifts (person_id, mailbox_hash, given_at) VALUES (?, ?, ?)
             ON CONFLICT DO NOTHING",
            &[person.as_str().into(), mailbox_hash.into(), at(given_at)],
        )?;
        Ok(())
    }
}
