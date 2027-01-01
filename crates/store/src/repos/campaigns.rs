//! Emails to groups of clients.

use jiff::civil::Date;
use jiff::{SignedDuration, Span, Timestamp};
use openmind_contract::campaigns::{Audience, AudienceOf, CampaignCounts};
use openmind_contract::typed::Within;
use openmind_core::campaign::DeliveryState;
use openmind_core::id::{Campaign, Id, Person, Studio};
use openmind_ports::database::{DbFault, Row, Sql, SqlValue};
use openmind_ports::repos::Saved;
use openmind_ports::repos::campaigns::{
    Among, CampaignRepo, CampaignRow, Fits, Moment, WaitingPerson,
};

use super::SqlRepos;
use super::passes_left::usable_passes;
use crate::columns::{
    as_json, at, chosen, first, json, maybe_at, maybe_parsed, maybe_time, number, parsed, saved,
    word,
};

/// Some people by their ids, and who of them fits the group: with the address their emails go to, if
/// they arrive there, and whether they agreed.
/// ?1: the studio. ?2: 1 for all studios of its merchant. ?3: a list of tags. ?4 and ?5: the
/// earliest visit that counts, for each of the two questions. ?6: now. ?7: a list of tags that rule
/// someone out. ?8: a list of services. ?9 and ?10: the fewest and the most visits. ?11: the
/// earliest that a first visit can be. ?12: the last day by which a pass ends. ?13: today. ?14: the
/// most visits left. ?15: what they hold. ?16: the one before them. ?17: how many.
///
/// `nearly`: who pays for a membership, waits for one to begin, or has a child who can come. They
/// hold nothing themselves, and an offer for those with nothing is not for them.
///
/// A tag that was removed is on nobody, and nobody can tell who had it. So a group without that tag
/// is empty, and the email reaches nobody it was to leave out.
///
/// Visits from before the studio moved here count too, or a client of many years would be new. Of
/// those only the name of the class is known, so they count for no class of ours.
///
/// Who only waited for a place that never came was not there.
///
/// If those are all the studios there are, someone who has not booked yet fits too.
///
/// It goes from the people to what they did, never through all visits. For everyone at once that
/// would take seconds at a large studio. `CROSS JOIN` keeps `SQLite` to that order.
const AUDIENCE: &str = concat!(
    "WITH places AS (
       SELECT studio_id FROM studios
       WHERE studio_id = ?1 OR (?2 = 1 AND merchant_id = (
         SELECT merchant_id FROM studios WHERE studio_id = ?1))
     ), those AS MATERIALIZED (
       SELECT person_id FROM people WHERE person_id > ?16 AND state = 'active'
       ORDER BY person_id LIMIT ?17
     ), near AS MATERIALIZED (
       SELECT person_id FROM those
       UNION SELECT dependent_id FROM guardianships
       WHERE guardian_id IN (SELECT person_id FROM those)
     ), visits AS MATERIALIZED (
       SELECT b.person_id, b.state, s.starts_at, s.service_id
       FROM those CROSS JOIN bookings AS b CROSS JOIN sessions AS s
       WHERE b.person_id = those.person_id AND s.session_id = b.session_id
         AND s.studio_id IN (SELECT studio_id FROM places) AND s.state <> 'cancelled'
       UNION ALL SELECT p.person_id, 'attended', unixepoch(p.on_day) * 1000, NULL
       FROM those CROSS JOIN past_visits AS p CROSS JOIN imports AS i
       WHERE p.person_id = those.person_id AND i.import_id = p.import_id
         AND i.studio_id IN (SELECT studio_id FROM places) AND p.outcome IN ('attended', 'unknown')
     ), came AS (
       SELECT person_id, starts_at, service_id FROM visits
       WHERE state IN ('booked', 'attended') AND starts_at <= ?6
     ), counted AS (
       SELECT person_id, count(*) AS n FROM came
       WHERE (?4 IS NULL OR starts_at >= ?4)
         AND (json_array_length(?8) = 0
           OR service_id IN (SELECT value FROM json_each(?8)))
       GROUP BY person_id
     ), ",
    usable_passes!(
        "(SELECT merchant_id FROM studios WHERE studio_id = ?1)",
        "?13",
        "('active', 'paused')",
        "e.person_id IN (SELECT person_id FROM near)"
    ),
    ", members AS MATERIALIZED (
       SELECT person_id FROM memberships
       WHERE merchant_id = (SELECT merchant_id FROM studios WHERE studio_id = ?1)
         AND person_id IN (SELECT person_id FROM near)
         AND state IN ('active', 'frozen', 'past_due', 'ending')
     ), nearly AS (
       SELECT payer_id AS person_id FROM memberships
       WHERE merchant_id = (SELECT merchant_id FROM studios WHERE studio_id = ?1)
         AND payer_id IN (SELECT person_id FROM those) AND state <> 'ended'
       UNION SELECT person_id FROM memberships
       WHERE merchant_id = (SELECT merchant_id FROM studios WHERE studio_id = ?1)
         AND person_id IN (SELECT person_id FROM those) AND state = 'pending'
       UNION SELECT guardian_id FROM guardianships
       WHERE guardian_id IN (SELECT person_id FROM those)
         AND (dependent_id IN (SELECT person_id FROM members)
           OR dependent_id IN (SELECT person_id FROM usable))
     ), fits AS (
       SELECT p.person_id,
         (SELECT CASE WHEN c.value IN (SELECT address FROM returned_mail) THEN NULL ELSE c.value END
          FROM contact_points AS c
          WHERE c.person_id = p.person_id AND c.kind = 'email'
          ORDER BY c.is_primary DESC, c.sign_in DESC LIMIT 1) AS email,
         (SELECT count(*) FROM consents AS said
          WHERE said.person_id = p.person_id AND said.channel = 'email'
            AND said.purpose = 'marketing' AND said.state = 'granted') AS agreed
       FROM those CROSS JOIN people AS p
       WHERE p.person_id = those.person_id
         AND (NOT EXISTS (SELECT 1 FROM studios
             WHERE studio_id NOT IN (SELECT studio_id FROM places))
           OR p.home_studio_id IN (SELECT studio_id FROM places)
           OR p.person_id IN (SELECT person_id FROM visits))
         AND (json_array_length(?3) = 0 OR p.person_id IN (
           SELECT person_id FROM person_tags
           WHERE tag_id IN (SELECT value FROM json_each(?3))))
         AND (json_array_length(?7) = 0 OR (
           NOT EXISTS (SELECT 1 FROM tags WHERE archived_at IS NOT NULL
             AND tag_id IN (SELECT value FROM json_each(?7)))
           AND p.person_id NOT IN (
             SELECT person_id FROM person_tags
             WHERE tag_id IN (SELECT value FROM json_each(?7)))))
         AND (?9 IS NULL OR p.person_id IN (
           SELECT person_id FROM counted WHERE n >= ?9))
         AND (?10 IS NULL OR p.person_id NOT IN (
           SELECT person_id FROM counted WHERE n > ?10))
         AND (?11 IS NULL OR p.person_id IN (
           SELECT person_id FROM came GROUP BY person_id HAVING min(starts_at) >= ?11))
         AND (?12 IS NULL OR (p.person_id NOT IN (SELECT person_id FROM members)
           AND p.person_id IN (
             SELECT person_id FROM usable GROUP BY person_id
             HAVING max(coalesce(ends_on, '9999')) <= ?12)))
         AND (?14 IS NULL OR (p.person_id NOT IN (SELECT person_id FROM members)
           AND p.person_id IN (
             SELECT person_id FROM usable GROUP BY person_id
             HAVING count(*) = count(uses_left) AND sum(uses_left) <= ?14)))
         AND (?15 IS NULL OR ?15 = CASE
           WHEN p.person_id IN (SELECT person_id FROM members) THEN 'membership'
           WHEN p.person_id IN (SELECT person_id FROM usable) THEN 'pass'
           WHEN p.person_id IN (SELECT person_id FROM nearly) THEN 'nearly'
           ELSE 'nothing' END)
         AND (?5 IS NULL OR (p.person_id NOT IN (
             SELECT person_id FROM visits
             WHERE starts_at >= ?5 AND (state IN ('booked', 'attended')
               OR (state IN ('held', 'waitlisted', 'offered') AND starts_at >= ?6)))
           AND p.person_id IN (
             SELECT person_id FROM visits
             WHERE state IN ('booked', 'attended') AND starts_at < ?5)))
     )
     SELECT those.person_id, fits.email, coalesce(fits.agreed, 0) AS agreed,
       CASE WHEN fits.person_id IS NULL THEN 0 ELSE 1 END AS is_one
     FROM those LEFT JOIN fits ON fits.person_id = those.person_id
     ORDER BY those.person_id"
);

/// Only the first of those who share an address gets the email.
const STAND_IN_LINE: &str = "INSERT INTO campaign_people (campaign_id, person_id, state)
     SELECT ?1, ?2, 'queued' WHERE NOT EXISTS (
       SELECT 1 FROM contact_points AS theirs
       JOIN campaign_people AS other ON other.person_id = theirs.person_id AND other.campaign_id = ?1
       WHERE theirs.kind = 'email' AND theirs.value = ?3 AND theirs.contact_point_id = (
         SELECT chosen.contact_point_id FROM contact_points AS chosen
         WHERE chosen.person_id = other.person_id AND chosen.kind = 'email'
         ORDER BY chosen.is_primary DESC, chosen.sign_in DESC LIMIT 1))";

/// So many days before now, as the audience asks it.
fn ago(days: Option<u16>, now: Timestamp) -> SqlValue {
    maybe_at(days.map(|days| {
        let time = SignedDuration::from_hours(i64::from(days).saturating_mul(24));
        now.checked_sub(time).unwrap_or(Timestamp::MIN)
    }))
}

/// Whoever asks for a time or a class asks for one visit at least, unless they ask for none.
fn fewest(audience: &Audience) -> Option<i64> {
    let asks = audience.visited_within_days.is_some() || !audience.service_ids.is_empty();
    let asks = asks && audience.max_visits != Some(0.into());
    let fewest = audience.min_visits.map(|n| i64::from(n.get()));
    fewest.or_else(|| asks.then_some(1))
}

fn last_day(days: u16, today: Date) -> String {
    let span = Span::new().days(i64::from(days));
    today.checked_add(span).unwrap_or(Date::MAX).to_string()
}

fn asked(campaign: &CampaignRow, moment: Moment) -> Result<Vec<SqlValue>, DbFault> {
    let audience = &campaign.audience;
    let Moment { now, today } = moment;
    let until = audience.pass_ends_within_days;
    let holds = audience.holds.as_ref().map(word).transpose()?;
    Ok(vec![
        campaign.studio.as_str().into(),
        i64::from(audience.of == AudienceOf::Company).into(),
        as_json(&audience.tag_ids)?,
        ago(audience.visited_within_days.map(Within::get), now),
        ago(audience.away_for_days.map(Within::get), now),
        at(now),
        as_json(&audience.without_tag_ids)?,
        as_json(&audience.service_ids)?,
        fewest(audience).into(),
        audience.max_visits.map(|n| i64::from(n.get())).into(),
        ago(audience.first_visit_within_days.map(Within::get), now),
        until
            .map(|days| last_day(days.get(), today))
            .as_deref()
            .into(),
        today.to_string().as_str().into(),
        audience.max_visits_left.map(|n| i64::from(n.get())).into(),
        holds.unwrap_or(SqlValue::Null),
    ])
}

fn campaign(row: &dyn Row) -> Result<CampaignRow, DbFault> {
    Ok(CampaignRow {
        id: parsed(row, "campaign_id")?,
        studio: parsed(row, "studio_id")?,
        plan: maybe_parsed(row, "plan_id")?,
        name: row.text("name")?,
        audience: json(row, "audience_json")?,
        letters: json(row, "letters_json")?,
        pictures: json(row, "pictures_json")?,
        state: chosen(row, "state")?,
        send_at: maybe_time(row, "send_at")?,
        origin: row.maybe_text("origin")?,
        author: parsed(row, "author_id")?,
        approved_by: maybe_parsed(row, "approved_by")?,
        version: number(row, "version")?,
    })
}

fn listed(row: &dyn Row) -> Result<(CampaignRow, CampaignCounts), DbFault> {
    let counts = CampaignCounts {
        waiting: number(row, "waiting")?,
        sent: number(row, "sent")?,
        skipped: number(row, "skipped")?,
        failed: number(row, "failed")?,
    };
    Ok((campaign(row)?, counts))
}

impl<S: Sql> SqlRepos<'_, S> {
    fn set_campaign_pictures(&self, row: &CampaignRow) -> Result<(), DbFault> {
        let gone = "DELETE FROM campaign_pictures WHERE campaign_id = ?";
        self.0.run(gone, &[row.id.as_str().into()])?;
        let sql = "INSERT INTO campaign_pictures (campaign_id, place, media_item_id)
                   SELECT ?, CAST(key AS INTEGER) + 1, value FROM json_each(?)";
        self.0
            .run(sql, &[row.id.as_str().into(), as_json(&row.pictures)?])?;
        Ok(())
    }
}

impl<S: Sql> CampaignRepo for SqlRepos<'_, S> {
    fn get(&self, id: &Id<Campaign>) -> Result<Option<CampaignRow>, DbFault> {
        let sql = "SELECT c.*,
             (SELECT json_group_array(media_item_id) FROM (
               SELECT media_item_id FROM campaign_pictures
               WHERE campaign_id = c.campaign_id ORDER BY place)) AS pictures_json
           FROM campaigns AS c WHERE c.campaign_id = ?";
        let found = self.0.rows(sql, &[id.as_str().into()], campaign)?;
        Ok(first(found))
    }

    fn list(
        &self,
        studios: &[Id<Studio>],
        at_most: u16,
    ) -> Result<Vec<(CampaignRow, CampaignCounts)>, DbFault> {
        self.0.rows(
            "SELECT c.*,
               (SELECT json_group_array(media_item_id) FROM (
                 SELECT media_item_id FROM campaign_pictures
                 WHERE campaign_id = c.campaign_id ORDER BY place)) AS pictures_json,
               count(*) FILTER (WHERE p.state IN ('queued', 'sending')) AS waiting,
               count(*) FILTER (WHERE p.state = 'sent') AS sent,
               count(*) FILTER (WHERE p.state = 'skipped') AS skipped,
               count(*) FILTER (WHERE p.state = 'failed') AS failed
             FROM (SELECT * FROM campaigns WHERE studio_id IN (SELECT value FROM json_each(?))
               ORDER BY campaign_id DESC LIMIT ?) AS c
             LEFT JOIN campaign_people AS p USING (campaign_id)
             GROUP BY c.campaign_id ORDER BY c.campaign_id DESC",
            &[as_json(studios)?, i64::from(at_most).into()],
            listed,
        )
    }

    fn add(&self, row: &CampaignRow, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO campaigns
               (campaign_id, studio_id, plan_id, name, audience_json, letters_json, state,
                author_id, created_at, version)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                row.id.as_str().into(),
                row.studio.as_str().into(),
                row.plan.as_ref().map(Id::as_str).into(),
                row.name.as_str().into(),
                as_json(&row.audience)?,
                as_json(&row.letters)?,
                word(&row.state)?,
                row.author.as_str().into(),
                at(now),
                i64::from(row.version).into(),
            ],
        )?;
        self.set_campaign_pictures(row)?;
        Ok(())
    }

    fn change(&self, row: &CampaignRow) -> Result<Saved, DbFault> {
        let changed = self.0.run(
            "UPDATE campaigns SET plan_id = ?, name = ?, audience_json = ?, letters_json = ?,
               state = ?, send_at = ?, origin = ?, approved_by = ?, version = version + 1
             WHERE campaign_id = ? AND version = ?",
            &[
                row.plan.as_ref().map(Id::as_str).into(),
                row.name.as_str().into(),
                as_json(&row.audience)?,
                as_json(&row.letters)?,
                word(&row.state)?,
                maybe_at(row.send_at),
                row.origin.as_deref().into(),
                row.approved_by.as_ref().map(Id::as_str).into(),
                row.id.as_str().into(),
                i64::from(row.version).into(),
            ],
        )?;
        let saved = saved(changed);
        if saved == Saved::Yes {
            self.set_campaign_pictures(row)?;
        }
        Ok(saved)
    }

    fn among(
        &self,
        campaign: &CampaignRow,
        now: Moment,
        (after, most): (Option<&Id<Person>>, u32),
    ) -> Result<Among, DbFault> {
        let mut values = asked(campaign, now)?;
        values.push(after.map_or("", Id::as_str).into());
        values.push(i64::from(most).into());
        let all = self.0.rows(AUDIENCE, &values, |row| {
            let fits = Fits {
                person: parsed(row, "person_id")?,
                email: row.maybe_text("email")?,
                has_agreed: row.int("agreed")? > 0,
            };
            Ok((row.int("is_one")? > 0, fits))
        })?;
        let is_full = u32::try_from(all.len()).is_ok_and(|len| len >= most);
        let last = all.last().filter(|_| is_full);
        Ok(Among {
            last: last.map(|(_, last)| last.person.clone()),
            fits: all
                .into_iter()
                .filter(|one| one.0)
                .map(|one| one.1)
                .collect(),
        })
    }

    fn open_line(&self, campaign: &Id<Campaign>) -> Result<(), DbFault> {
        let sql = "UPDATE campaigns SET line_after = '' WHERE campaign_id = ?";
        self.0.run(sql, &[campaign.as_str().into()])?;
        Ok(())
    }

    fn line_up(&self, campaign: &CampaignRow, now: Moment, most: u32) -> Result<bool, DbFault> {
        let id = campaign.id.as_str();
        let sql = "SELECT line_after FROM campaigns WHERE campaign_id = ?";
        let open = self
            .0
            .rows(sql, &[id.into()], |row| row.maybe_text("line_after"))?;
        let Some(after) = first(open).flatten() else {
            return Ok(false);
        };
        let after = (!after.is_empty()).then(|| after.parse()).transpose();
        let after = after.map_err(|_| DbFault::Corrupt {
            column: "line_after",
        })?;
        let among = self.among(campaign, now, (after.as_ref(), most))?;
        for one in among.fits.iter().filter(|one| one.has_agreed) {
            if let Some(email) = &one.email {
                let values = [id.into(), one.person.as_str().into(), email.as_str().into()];
                self.0.run(STAND_IN_LINE, &values)?;
            }
        }
        let last = among.last.as_ref().map(Id::as_str);
        let sql = "UPDATE campaigns SET line_after = ? WHERE campaign_id = ?";
        self.0.run(sql, &[last.into(), id.into()])?;
        Ok(last.is_some())
    }

    fn next_in_line(&self, campaign: &Id<Campaign>) -> Result<Option<WaitingPerson>, DbFault> {
        let found = self.0.rows(
            "SELECT person_id, first_sent_at FROM campaign_people
             WHERE campaign_id = ? AND state IN ('queued', 'sending')
             ORDER BY state DESC, person_id LIMIT 1",
            &[campaign.as_str().into()],
            |row| {
                Ok(WaitingPerson {
                    person: parsed(row, "person_id")?,
                    first_sent_at: maybe_time(row, "first_sent_at")?,
                })
            },
        )?;
        Ok(first(found))
    }

    fn hand_over(
        &self,
        campaign: &Id<Campaign>,
        person: &Id<Person>,
        now: Timestamp,
    ) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE campaign_people
             SET state = 'sending', first_sent_at = coalesce(first_sent_at, ?)
             WHERE campaign_id = ? AND person_id = ?",
            &[at(now), campaign.as_str().into(), person.as_str().into()],
        )?;
        Ok(())
    }

    fn take_back(&self, campaign: &Id<Campaign>, person: &Id<Person>) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE campaign_people SET state = 'queued', first_sent_at = NULL
             WHERE campaign_id = ? AND person_id = ? AND state = 'sending'",
            &[campaign.as_str().into(), person.as_str().into()],
        )?;
        Ok(())
    }

    fn settle(
        &self,
        campaign: &Id<Campaign>,
        person: &Id<Person>,
        state: DeliveryState,
        now: Timestamp,
    ) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE campaign_people SET state = ?, settled_at = ?
             WHERE campaign_id = ? AND person_id = ?",
            &[
                word(&state)?,
                at(now),
                campaign.as_str().into(),
                person.as_str().into(),
            ],
        )?;
        Ok(())
    }

    fn let_go(&self, campaign: &Id<Campaign>, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "DELETE FROM campaign_people WHERE campaign_id = ? AND state = 'queued'",
            &[campaign.as_str().into()],
        )?;
        self.give_up(campaign, now)
    }

    fn give_up(&self, campaign: &Id<Campaign>, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE campaign_people SET state = 'failed', settled_at = ?
             WHERE campaign_id = ? AND state IN ('queued', 'sending')",
            &[at(now), campaign.as_str().into()],
        )?;
        Ok(())
    }
}
