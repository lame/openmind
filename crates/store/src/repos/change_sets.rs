//! Changes that were proposed together.

use std::collections::BTreeMap;

use openmind_core::id::{ChangeSet, Id};
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::change_sets::{
    ChangeSetRepo, ChangeSetRow, Decision, Mark, NewChangeSet, Whose,
};

use super::SqlRepos;
use crate::columns::{as_json, at, chosen, first, json, maybe_parsed, number, parsed, time, word};

const SELECT_ONE: &str = "
SELECT s.*, p.given_name || ' ' || p.family_name AS person_name, c.name AS program
FROM change_sets s JOIN people p USING (person_id)
LEFT JOIN api_grants g USING (api_grant_id) LEFT JOIN api_clients c USING (api_client_id)
WHERE s.change_set_id = ?";
const SELECT_ALL: &str = "
SELECT s.*, p.given_name || ' ' || p.family_name AS person_name, c.name AS program
FROM change_sets s JOIN people p USING (person_id)
LEFT JOIN api_grants g USING (api_grant_id) LEFT JOIN api_clients c USING (api_client_id)
WHERE (?1 IS NULL OR s.person_id = ?1) AND (?2 IS NULL OR s.api_grant_id = ?2)
ORDER BY s.created_at DESC, s.change_set_id DESC LIMIT 100";

fn read(row: &dyn Row) -> Result<ChangeSetRow, DbFault> {
    Ok(ChangeSetRow {
        set: NewChangeSet {
            id: parsed(row, "change_set_id")?,
            title: row.text("title")?,
            grant: maybe_parsed(row, "api_grant_id")?,
            person: parsed(row, "person_id")?,
            changes: json(row, "changes_json")?,
            previews: json(row, "previews_json")?,
            needs_person: row.int("needs_person")? == 1,
            proposed_at: time(row, "created_at")?,
            expires_at: time(row, "expires_at")?,
        },
        state: chosen(row, "state")?,
        person_name: row.text("person_name")?.trim().to_owned(),
        program: row.maybe_text("program")?,
    })
}

impl<S: Sql> ChangeSetRepo for SqlRepos<'_, S> {
    fn propose(&self, new: &NewChangeSet) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO change_sets (change_set_id, title, api_grant_id, person_id, changes_json,
               previews_json, needs_person, state, created_at, expires_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, 'open', ?, ?)",
            &[
                new.id.as_str().into(),
                new.title.as_str().into(),
                new.grant.as_ref().map(Id::as_str).into(),
                new.person.as_str().into(),
                as_json(&new.changes)?,
                as_json(&new.previews)?,
                i64::from(new.needs_person).into(),
                at(new.proposed_at),
                at(new.expires_at),
            ],
        )?;
        Ok(())
    }

    fn change_set(&self, id: &Id<ChangeSet>) -> Result<Option<ChangeSetRow>, DbFault> {
        let found = self.0.rows(SELECT_ONE, &[id.as_str().into()], read)?;
        Ok(first(found))
    }

    fn change_sets(&self, of: Whose<'_>) -> Result<Vec<ChangeSetRow>, DbFault> {
        let (person, grant) = match of {
            Whose::Everyone => (None, None),
            Whose::Person(person) => (Some(person.as_str()), None),
            Whose::Grant(grant) => (None, Some(grant.as_str())),
        };
        self.0
            .rows(SELECT_ALL, &[person.into(), grant.into()], read)
    }

    fn decide(&self, id: &Id<ChangeSet>, decision: &Decision<'_>) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE change_sets SET state = ?, decided_by = ?, decided_at = ?, previews_json = ?
             WHERE change_set_id = ?",
            &[
                word(&decision.state)?,
                decision.by.as_str().into(),
                at(decision.at),
                as_json(&decision.previews)?,
                id.as_str().into(),
            ],
        )?;
        Ok(())
    }

    fn mark(&self) -> Result<Mark, DbFault> {
        let found = self.0.rows(
            "SELECT (SELECT coalesce(max(seq), 0) FROM events) AS last_event,
               (SELECT count(*) FROM sessions WHERE state IN ('draft', 'open')) AS planned",
            &[],
            |row| {
                Ok(Mark {
                    last_event: row.int("last_event")?,
                    planned_sessions: number(row, "planned")?,
                })
            },
        )?;
        first(found).ok_or(DbFault::Unavailable)
    }

    fn happened_since(&self, mark: Mark) -> Result<BTreeMap<String, u32>, DbFault> {
        let counts = self.0.rows(
            "SELECT kind, count(*) AS n FROM events WHERE seq > ? GROUP BY kind",
            &[mark.last_event.into()],
            |row| Ok((row.text("kind")?, number(row, "n")?)),
        )?;
        Ok(counts.into_iter().collect())
    }

    fn name_of(&self, id: &str) -> Result<Option<String>, DbFault> {
        let kind = id.split('_').next();
        let Some((_, sql)) = NAMED.iter().find(|(named, _)| Some(*named) == kind) else {
            return Ok(None);
        };
        let found = self
            .0
            .rows(sql, &[id.into()], |row| row.maybe_text("name"))?;
        Ok(first(found).flatten())
    }
}

/// How each kind of thing is named, by the start of its id. A service is called by its name in the
/// company's own language. A change may name only these, so a new kind needs a line here.
pub const NAMED: &[(&str, &str)] = &[
    ("stu", "SELECT name FROM studios WHERE studio_id = ?"),
    ("loc", "SELECT name FROM locations WHERE location_id = ?"),
    ("roo", "SELECT name FROM rooms WHERE room_id = ?"),
    (
        "tim",
        "SELECT coalesce(t.title, l.note) || ': ' || printf('%.2f h', l.minutes / 60.0) AS name
         FROM time_lines AS l LEFT JOIN tasks AS t USING (task_id) WHERE l.time_line_id = ?",
    ),
    ("tag", "SELECT name FROM tags WHERE tag_id = ?"),
    // Whom it is about, and never what it says.
    (
        "nte",
        "SELECT rtrim(p.given_name || ' ' || p.family_name) AS name
         FROM notes JOIN people AS p USING (person_id) WHERE note_id = ?",
    ),
    (
        "fts",
        "SELECT f.name || ': ' || (t.plan_json ->> 'name') AS name
         FROM flag_tests AS t JOIN flags AS f USING (flag_key) WHERE t.flag_test_id = ?",
    ),
    (
        "fpl",
        "SELECT f.name || rtrim(': ' || p.note, ': ') AS name
         FROM flag_plans AS p JOIN flags AS f USING (flag_key) WHERE p.flag_plan_id = ?",
    ),
    (
        "mer",
        "SELECT name FROM merchants WHERE merchant_id = ?",
    ),
    (
        "dsc",
        "SELECT code AS name FROM discounts WHERE discount_id = ?",
    ),
    (
        "tax",
        "SELECT name || ' ' || rate_millionths / 10000.0 || '%' AS name FROM tax_rates WHERE tax_rate_id = ?",
    ),
    (
        "liv",
        "SELECT json_extract(said.value, '$.title') AS name
         FROM live_events, json_each(live_events.copy_json) AS said
         LEFT JOIN company ON company.default_locale = said.key
         WHERE live_event_id = ? ORDER BY company.default_locale IS NULL LIMIT 1",
    ),
    (
        "vid",
        "SELECT json_extract(said.value, '$.title') AS name
         FROM videos, json_each(videos.copy_json) AS said
         LEFT JOIN company ON company.default_locale = said.key
         WHERE video_id = ? ORDER BY company.default_locale IS NULL LIMIT 1",
    ),
    (
        "prd",
        "SELECT json_extract(said.value, '$.name') AS name
         FROM products, json_each(products.copy_json) AS said
         LEFT JOIN company ON company.default_locale = said.key
         WHERE product_id = ? ORDER BY company.default_locale IS NULL LIMIT 1",
    ),
    (
        "prc",
        "SELECT json_extract(said.value, '$.name') || ': ' || CASE WHEN merchants.currency IN ('CLP','ISK','JPY','KRW','PYG','VND','XAF','XOF','XPF')
                THEN amount_cents ELSE printf('%.2f', amount_cents / 100.0) END
           || ' ' || merchants.currency
           || coalesce(', ' || label, '') AS name
         FROM prices JOIN products USING (product_id) JOIN merchants USING (merchant_id),
           json_each(products.copy_json) AS said
         LEFT JOIN company ON company.default_locale = said.key
         WHERE price_id = ? ORDER BY company.default_locale IS NULL LIMIT 1",
    ),
    (
        "opt",
        "SELECT json_extract(said.value, '$.name') AS name
         FROM appointment_options, json_each(appointment_options.copy_json) AS said
         LEFT JOIN company ON company.default_locale = said.key
         WHERE appointment_option_id = ? ORDER BY company.default_locale IS NULL LIMIT 1",
    ),
    (
        "req",
        "SELECT p.given_name || ' ' || p.family_name AS name
         FROM appointment_requests JOIN people AS p USING (person_id) WHERE request_id = ?",
    ),
    (
        "crn",
        "SELECT json_extract(said.value, '$.name')
           || coalesce(', ' || (SELECT min(local_on) || ' ' || local_time FROM sessions
                WHERE course_run_id = course_runs.course_run_id), '')
           || ', ' || studios.name AS name
         FROM course_runs JOIN services USING (service_id) JOIN studios USING (studio_id),
           json_each(services.copy_json) AS said
         LEFT JOIN company ON company.default_locale = said.key
         WHERE course_run_id = ? ORDER BY company.default_locale IS NULL LIMIT 1",
    ),
    ("frm", "SELECT name FROM forms WHERE form_id = ?"),
    (
        "fan",
        "SELECT p.given_name || ' ' || p.family_name AS name
         FROM form_answers JOIN people AS p USING (person_id) WHERE form_answer_id = ?",
    ),
    // Not what the client calls it.
    (
        "plc",
        "SELECT p.given_name || ' ' || p.family_name AS name
         FROM client_places JOIN people AS p USING (person_id) WHERE client_place_id = ?",
    ),
    (
        "std",
        "SELECT p.given_name || ' ' || p.family_name AS name
         FROM standing_appointments JOIN people AS p USING (person_id) WHERE standing_id = ?",
    ),
    (
        "lev",
        "SELECT name FROM client_levels WHERE client_level_id = ?",
    ),
    ("chn", "SELECT name FROM channels WHERE channel_id = ?"),
    ("mpl", "SELECT name FROM marketing_plans WHERE plan_id = ?"),
    ("cmp", "SELECT name FROM campaigns WHERE campaign_id = ?"),
    ("tsk", "SELECT title AS name FROM tasks WHERE task_id = ?"),
    ("tln", "SELECT name FROM task_lanes WHERE task_lane_id = ?"),
    ("tkd", "SELECT name FROM task_kinds WHERE task_kind_id = ?"),
    ("prj", "SELECT name FROM projects WHERE project_id = ?"),
    ("fed", "SELECT name FROM social_feeds WHERE feed_id = ?"),
    ("ide", "SELECT title AS name FROM ideas WHERE idea_id = ?"),
    (
        "med",
        "SELECT title AS name FROM media_items WHERE media_item_id = ?",
    ),
    (
        "per",
        "SELECT trim(given_name || ' ' || family_name) AS name FROM people WHERE person_id = ?",
    ),
    (
        "cnt",
        "SELECT value AS name FROM contact_points WHERE contact_point_id = ?",
    ),
    (
        "ple",
        "SELECT client_levels.name || ', ' || trim(given_name || ' ' || family_name) AS name
         FROM person_levels JOIN client_levels USING (client_level_id) JOIN people USING (person_id)
         WHERE person_level_id = ?",
    ),
    (
        "svc",
        "SELECT json_extract(said.value, '$.name') AS name
         FROM services, json_each(services.copy_json) AS said
         LEFT JOIN company ON company.default_locale = said.key
         WHERE service_id = ? ORDER BY company.default_locale IS NULL LIMIT 1",
    ),
    (
        "ser",
        // The first day also tells the weekday, which may be all that sets two of them apart.
        "SELECT json_extract(said.value, '$.name') || ', ' || series.local_time || ', '
           || coalesce((SELECT min(local_on) FROM sessions WHERE series_id = series.series_id),
                series.from_on)
           || ', ' || studios.name || coalesce(', ' || rooms.name, '') AS name
         FROM series JOIN services USING (service_id) JOIN studios USING (studio_id)
         LEFT JOIN rooms USING (room_id), json_each(services.copy_json) AS said
         LEFT JOIN company ON company.default_locale = said.key
         WHERE series_id = ? ORDER BY company.default_locale IS NULL LIMIT 1",
    ),
    (
        "ses",
        "SELECT json_extract(said.value, '$.name') || ', ' || local_on || ' ' || local_time || ', '
           || studios.name || coalesce(', ' || rooms.name, '') AS name
         FROM sessions JOIN services USING (service_id) JOIN studios USING (studio_id)
         LEFT JOIN rooms USING (room_id), json_each(services.copy_json) AS said
         LEFT JOIN company ON company.default_locale = said.key
         WHERE session_id = ? ORDER BY company.default_locale IS NULL LIMIT 1",
    ),
    (
        "sub",
        "SELECT json_extract(said.value, '$.name') || ', ' || local_on || ' ' || local_time || ', '
           || studios.name || coalesce(': ' || trim(p.given_name || ' ' || p.family_name), '') AS name
         FROM substitution_requests AS r JOIN sessions USING (session_id)
         JOIN services USING (service_id) JOIN studios USING (studio_id)
         LEFT JOIN people AS p ON p.person_id = r.taken_by, json_each(services.copy_json) AS said
         LEFT JOIN company ON company.default_locale = said.key
         WHERE substitution_id = ? ORDER BY company.default_locale IS NULL LIMIT 1",
    ),
    (
        "pst",
        "SELECT channels.name || ': '
           || trim(coalesce(json_extract(body_json, '$.title'), '') || char(10)
             || coalesce(json_extract(body_json, '$.text'), '') || char(10)
             || coalesce(json_extract(body_json, '$.first_comment'), ''), char(10))
           || coalesce(' [' || (SELECT group_concat(media_items.title, ', ')
                FROM json_each(body_json, '$.media') AS shown
                JOIN media_items ON media_item_id = shown.value) || ']', '')
           || coalesce(strftime(' (%Y-%m-%d %H:%M UTC)', publish_at / 1000, 'unixepoch'), '') AS name
         FROM social_posts JOIN channels USING (channel_id) WHERE social_post_id = ?",
    ),
    (
        "exp",
        "SELECT experiments.name || coalesce(' (' || group_concat(experiment_versions.name || ': '
           || coalesce(json_extract(content_json, '$.heading'), '') || ' '
           || coalesce(json_extract(content_json, '$.text'), '') || ' '
           || coalesce(json_extract(content_json, '$.button'), '') || ' '
           || coalesce(json_extract(content_json, '$.link'), ''), '; ') || ')', '') AS name
         FROM experiments LEFT JOIN experiment_versions USING (experiment_id)
         WHERE experiment_id = ? GROUP BY experiment_id",
    ),
    (
        "exv",
        "SELECT name || ': ' || trim(coalesce(json_extract(content_json, '$.heading'), '') || ' '
           || coalesce(json_extract(content_json, '$.text'), '') || ' '
           || coalesce(json_extract(content_json, '$.button'), '') || ' '
           || coalesce(json_extract(content_json, '$.link'), '')) AS name
         FROM experiment_versions WHERE experiment_version_id = ?",
    ),
    (
        "bkg",
        "SELECT trim(given_name || ' ' || family_name) || ', '
           || json_extract(said.value, '$.name') || ', ' || local_on || ' ' || local_time AS name
         FROM bookings JOIN people USING (person_id) JOIN sessions USING (session_id)
         JOIN services USING (service_id), json_each(services.copy_json) AS said
         LEFT JOIN company ON company.default_locale = said.key
         WHERE booking_id = ? ORDER BY company.default_locale IS NULL LIMIT 1",
    ),
    (
        "pas",
        // The last day tells two passes of the same kind apart.
        "SELECT trim(given_name || ' ' || family_name) || ', '
           || json_extract(said.value, '$.name') || coalesce(', ' || expires_on, '') AS name
         FROM entitlements JOIN people USING (person_id) JOIN products USING (product_id),
           json_each(products.copy_json) AS said
         LEFT JOIN company ON company.default_locale = said.key
         WHERE entitlement_id = ? ORDER BY company.default_locale IS NULL LIMIT 1",
    ),
];
