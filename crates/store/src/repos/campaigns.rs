//! Emails to groups of clients.

use jiff::civil::Date;
use jiff::{SignedDuration, Span, Timestamp};
use openmind_contract::campaigns::{Audience, AudienceCounts, AudienceOf, CampaignCounts};
use openmind_core::campaign::DeliveryState;
use openmind_core::id::{Campaign, Id, Person, Studio};
use openmind_ports::database::{DbFault, Row, Sql, SqlValue};
use openmind_ports::repos::Saved;
use openmind_ports::repos::campaigns::{CampaignRepo, CampaignRow, Moment, WaitingPerson};

use super::SqlRepos;
use crate::columns::{
    as_json, at, chosen, first, json, maybe_at, maybe_parsed, maybe_time, number, parsed, saved,
    word,
};

/// Everyone who fits the group, with the address their emails go to, if they arrive there, and
/// whether they agreed.
/// ?1: the studio. ?2: 1 for all studios of its merchant. ?3: a list of tags. ?4 and ?5: the
/// earliest visit that counts, for each of the two questions. ?6: now. ?7: a list of tags that rule
/// someone out. ?8: a list of services. ?9 and ?10: the fewest and the most visits. ?11: the
/// earliest that a first visit can be. ?12: the last day by which a pass ends. ?13: today. ?14: the
/// most visits left. ?15: what they hold.
///
/// `held`: a pass that begins with its first visit has no days of its own, so its end is worked out
/// as `Lasts::last_day` does: a month from January 31 is the last of February. `usable`: it has no
/// `ends_on` while nobody can know its end, as before its first visit and while it is frozen.
/// `nearly`: who pays for a membership, waits for one to begin, or has a child who can come. They
/// hold nothing themselves, and an offer for those with nothing is not for them.
///
/// A tag that was removed is on nobody, and nobody can tell who had it. So a group without that tag
/// is empty, and the email reaches nobody it was to leave out.
///
/// Visits from before the studio moved here count too, or a client of many years would be new. Of
/// those only the name of the class is known, so they count for no class of ours.
///
/// Who only waited for a place that never came was not there. Who came lately is read
/// once for all people, not once for each of them, or it takes many seconds for a large company.
///
/// If those are all the studios there are, someone who has not booked yet fits too.
macro_rules! audience {
    ($then:literal) => {
        concat!(
            "WITH places AS (
               SELECT studio_id FROM studios
               WHERE studio_id = ?1 OR (?2 = 1 AND merchant_id = (
                 SELECT merchant_id FROM studios WHERE studio_id = ?1))
             ), visits AS (
               SELECT b.person_id, b.state, s.starts_at, s.service_id
               FROM bookings AS b JOIN sessions AS s USING (session_id)
               WHERE s.studio_id IN places AND s.state <> 'cancelled'
               UNION ALL SELECT p.person_id, 'attended', unixepoch(p.on_day) * 1000, NULL
               FROM past_visits AS p JOIN imports AS i USING (import_id)
               WHERE i.studio_id IN places AND p.outcome IN ('attended', 'unknown')
             ), came AS (
               SELECT person_id, starts_at, service_id FROM visits
               WHERE state IN ('booked', 'attended') AND starts_at <= ?6
             ), counted AS (
               SELECT person_id, count(*) AS n FROM came
               WHERE (?4 IS NULL OR starts_at >= ?4)
                 AND (json_array_length(?8) = 0
                   OR service_id IN (SELECT value FROM json_each(?8)))
               GROUP BY person_id
             ), held AS MATERIALIZED (
               SELECT e.person_id, e.state, e.starts_on, e.expires_on,
                 p.terms_json ->> '$.valid.lasts.type' AS unit,
                 p.terms_json ->> '$.valid.lasts.count' AS length,
                 e.uses_granted - (
                   SELECT coalesce(sum(u.uses), 0) FROM entitlement_uses AS u
                   WHERE u.entitlement_id = e.entitlement_id) AS uses_left,
                 CASE WHEN e.starts_on IS NULL THEN (
                   SELECT min(s.local_on) FROM bookings AS b JOIN sessions AS s USING (session_id)
                   WHERE b.booking_id IN (SELECT booking_id FROM entitlement_uses AS u
                     WHERE u.entitlement_id = e.entitlement_id
                     GROUP BY booking_id HAVING sum(u.uses) > 0)) END AS first_used
               FROM entitlements AS e JOIN products AS p USING (product_id)
               WHERE e.merchant_id = (SELECT merchant_id FROM studios WHERE studio_id = ?1)
                 AND e.source <> 'membership' AND e.state IN ('active', 'paused')
             ), usable AS MATERIALIZED (
               SELECT person_id, uses_left, ends_on FROM (
                 SELECT person_id, uses_left, CASE
                   WHEN state = 'paused' THEN NULL
                   WHEN starts_on IS NOT NULL THEN expires_on
                   WHEN unit = 'days' THEN date(first_used, '+' || length || ' days')
                   WHEN unit = 'months' THEN min(date(first_used, '+' || length || ' months'),
                     date(first_used, 'start of month', '+' || (length + 1) || ' months', '-1 day'))
                   END AS ends_on
                 FROM held WHERE uses_left IS NULL OR uses_left > 0)
               WHERE ends_on IS NULL OR ends_on >= ?13
             ), members AS (
               SELECT person_id FROM memberships
               WHERE merchant_id = (SELECT merchant_id FROM studios WHERE studio_id = ?1)
                 AND state IN ('active', 'frozen', 'past_due', 'ending')
             ), nearly AS (
               SELECT payer_id FROM memberships
               WHERE merchant_id = (SELECT merchant_id FROM studios WHERE studio_id = ?1)
                 AND state <> 'ended'
               UNION SELECT person_id FROM memberships
               WHERE merchant_id = (SELECT merchant_id FROM studios WHERE studio_id = ?1)
                 AND state = 'pending'
               UNION SELECT guardian_id FROM guardianships
               WHERE dependent_id IN members OR dependent_id IN (SELECT person_id FROM usable)
             ), fits AS (
               SELECT p.person_id,
                 (SELECT iif(c.value IN (SELECT address FROM returned_mail), NULL, c.value)
                  FROM contact_points AS c
                  WHERE c.person_id = p.person_id AND c.kind = 'email'
                  ORDER BY c.is_primary DESC, c.sign_in DESC LIMIT 1) AS email,
                 EXISTS (SELECT 1 FROM consents AS said
                  WHERE said.person_id = p.person_id AND said.channel = 'email'
                    AND said.purpose = 'marketing' AND said.state = 'granted') AS agreed
               FROM people AS p
               WHERE p.state = 'active'
                 AND (NOT EXISTS (SELECT 1 FROM studios WHERE studio_id NOT IN places)
                   OR p.home_studio_id IN places
                   OR EXISTS (SELECT 1 FROM visits WHERE visits.person_id = p.person_id))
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
                 AND (?12 IS NULL OR (p.person_id NOT IN members AND p.person_id IN (
                   SELECT person_id FROM usable GROUP BY person_id
                   HAVING max(coalesce(ends_on, '9999')) <= ?12)))
                 AND (?14 IS NULL OR (p.person_id NOT IN members AND p.person_id IN (
                   SELECT person_id FROM usable GROUP BY person_id
                   HAVING count(*) = count(uses_left) AND sum(uses_left) <= ?14)))
                 AND (?15 IS NULL OR ?15 = CASE
                   WHEN p.person_id IN members THEN 'membership'
                   WHEN p.person_id IN (SELECT person_id FROM usable) THEN 'pass'
                   WHEN p.person_id IN nearly THEN 'nearly'
                   ELSE 'nothing' END)
                 AND (?5 IS NULL OR (p.person_id NOT IN (
                     SELECT person_id FROM visits
                     WHERE starts_at >= ?5 AND (state IN ('booked', 'attended')
                       OR (state IN ('held', 'waitlisted', 'offered') AND starts_at >= ?6)))
                   AND EXISTS (
                     SELECT 1 FROM visits WHERE visits.person_id = p.person_id
                       AND state IN ('booked', 'attended') AND starts_at < ?5)))
             ) ",
            $then
        )
    };
}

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
    let asks = asks && audience.max_visits != Some(0);
    let fewest = audience.min_visits.map(i64::from);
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
        ago(audience.visited_within_days, now),
        ago(audience.away_for_days, now),
        at(now),
        as_json(&audience.without_tag_ids)?,
        as_json(&audience.service_ids)?,
        fewest(audience).into(),
        audience.max_visits.map(i64::from).into(),
        ago(audience.first_visit_within_days, now),
        until.map(|days| last_day(days, today)).as_deref().into(),
        today.to_string().as_str().into(),
        audience.max_visits_left.map(i64::from).into(),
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

impl<S: Sql> CampaignRepo for SqlRepos<'_, S> {
    fn get(&self, id: &Id<Campaign>) -> Result<Option<CampaignRow>, DbFault> {
        let found = self.0.rows(
            "SELECT * FROM campaigns WHERE campaign_id = ?",
            &[id.as_str().into()],
            campaign,
        )?;
        Ok(first(found))
    }

    fn list(
        &self,
        studios: &[Id<Studio>],
        at_most: u16,
    ) -> Result<Vec<(CampaignRow, CampaignCounts)>, DbFault> {
        self.0.rows(
            "SELECT c.*,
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
        Ok(saved(changed))
    }

    fn count(&self, campaign: &CampaignRow, now: Moment) -> Result<AudienceCounts, DbFault> {
        let counts = self.0.rows(
            audience!(
                "SELECT count(*) AS people, count(*) FILTER (WHERE agreed) AS agreed,
                   count(DISTINCT email) FILTER (WHERE agreed) AS emails
                 FROM fits"
            ),
            &asked(campaign, now)?,
            |row| {
                Ok(AudienceCounts {
                    people: number(row, "people")?,
                    agreed: number(row, "agreed")?,
                    emails: number(row, "emails")?,
                })
            },
        )?;
        Ok(first(counts).unwrap_or_default())
    }

    fn line_up(&self, campaign: &CampaignRow, now: Moment) -> Result<(), DbFault> {
        let mut values = asked(campaign, now)?;
        values.push(campaign.id.as_str().into());
        self.0.run(
            audience!(
                "INSERT INTO campaign_people (campaign_id, person_id, state)
                 SELECT ?16, min(person_id), 'queued' FROM fits
                 WHERE agreed AND email IS NOT NULL GROUP BY email"
            ),
            &values,
        )?;
        Ok(())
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
