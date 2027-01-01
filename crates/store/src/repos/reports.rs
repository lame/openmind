//! What reports count, straight from the bookings, memberships and passes.
//!
//! In every statement `?1` are the studios, and `?2` to `?3` the days. A place that nobody marked
//! counts as a visit from `?4` on, a day after the end, because only a studio that marks nobody
//! leaves it so. `?5` is now, and only what is over counts.

use std::collections::BTreeMap;

use jiff::civil::Date;
use openmind_core::booking::TO_SET_RIGHT;
use openmind_core::id::{Id, Person, Studio};
use openmind_core::report::{
    AttendanceCounts, COMES_BACK_WITHIN, Days, FirstVisitCounts, PeopleBehind,
};
use openmind_ports::database::{DbFault, Row, Sql, SqlValue};
use openmind_ports::repos::people::PersonName;
use openmind_ports::repos::reports::{
    Asked, AttendanceRow, Behind, BehindRow, Brought, FirstVisitRow, Holders, HoldersUntil,
    Members, ReportRepo,
};
use openmind_ports::two_texts;

use super::SqlRepos;
use crate::columns::{as_json, at, first, maybe_parsed, number, parsed};

macro_rules! here {
    ($table:literal) => {
        concat!($table, ".studio_id IN (SELECT value FROM json_each(?1))")
    };
    ($table:literal, there) => {
        concat!(
            $table,
            ".studio_id IN (SELECT json_array_elements_text(?1::json))"
        )
    };
}

/// Whether the booking `b` of the session `s` was a visit. It says which states a session is not in:
/// asked for those it is in, SQLite reads all sessions there ever were by their state, and not the few
/// of these days.
macro_rules! came {
    () => {
        "(s.ends_at <= iif(b.state = 'attended', ?5, ?4) AND b.state IN ('attended', 'booked')
           AND s.state NOT IN ('draft', 'cancelled'))"
    };
    (there) => {
        "((s.ends_at <= ?4 OR (b.state = 'attended' AND s.ends_at <= ?5))
           AND b.state IN ('attended', 'booked') AND s.state NOT IN ('draft', 'cancelled'))"
    };
}

macro_rules! lead {
    () => {
        "(SELECT t.person_id FROM session_staff AS t
          WHERE t.session_id = s.session_id AND t.duty = 'lead')"
    };
}

/// How many bookings of the session `s` are so.
macro_rules! bookings {
    ($which:expr) => {
        concat!(
            "(SELECT count(*) FROM bookings AS b WHERE b.session_id = s.session_id AND ",
            $which,
            ")"
        )
    };
}

/// Whoever cancels a private session late has it called off, and still cancelled late. Those who
/// cancelled a class before the studio did are not held against anyone.
macro_rules! late {
    () => {
        "(b.state = 'late_cancelled'
          AND (s.state <> 'cancelled' OR s.appointment_option_id IS NOT NULL))"
    };
}

const ATTENDANCE: &str = two_texts!(
    sqlite: concat!(
    "WITH held AS (
       SELECT s.service_id, ",
    lead!(),
    " AS instructor_id, substr(s.local_on, 1, 7) || '-01' AS month,
         (strftime('%w', s.local_on) + 6) % 7 AS weekday, s.local_time,
         s.appointment_option_id IS NOT NULL AS is_private, s.state = 'cancelled' AS is_off,
         s.capacity + s.online_capacity AS places, ",
    bookings!(came!()),
    " AS visits, ",
    bookings!("b.state = 'no_show' AND s.state <> 'cancelled'"),
    " AS no_shows, ",
    bookings!(late!()),
    " AS late_cancels, ",
    bookings!("b.state = 'booked' AND s.ends_at > ?4 AND s.state <> 'cancelled'"),
    " AS not_marked
       FROM sessions AS s
       WHERE ",
    here!("s"),
    " AND s.local_on BETWEEN ?2 AND ?3 AND s.state <> 'draft'
         AND s.ends_at <= ?5)
     SELECT service_id, instructor_id, month, weekday, local_time,
       sum(NOT is_private AND NOT is_off) AS classes,
       sum(is_private AND NOT is_off) AS private_sessions,
       sum(iif(is_private OR is_off, 0, places)) AS places,
       sum(iif(is_private, 0, visits)) AS class_visits,
       sum(iif(is_private, visits, 0)) AS private_visits,
       sum(no_shows) AS no_shows, sum(late_cancels) AS late_cancels,
       sum(not_marked) AS not_marked, sum(is_off AND NOT is_private) AS called_off
     FROM held WHERE NOT (is_private AND is_off AND late_cancels = 0)
     GROUP BY service_id, instructor_id, month, weekday, local_time
     ORDER BY service_id, instructor_id, month, weekday, local_time"
),
    postgres: concat!(
        "WITH held AS (
       SELECT s.service_id, ",
        lead!(),
        " AS instructor_id, substr(s.local_on, 1, 7) || '-01' AS month,
         extract(isodow FROM s.local_on::date)::bigint - 1 AS weekday, s.local_time,
         s.appointment_option_id IS NOT NULL AS is_private, s.state = 'cancelled' AS is_off,
         s.capacity + s.online_capacity AS places, ",
        bookings!(came!(there)),
        " AS visits, ",
        bookings!("b.state = 'no_show' AND s.state <> 'cancelled'"),
        " AS no_shows, ",
        bookings!(late!()),
        " AS late_cancels, ",
        bookings!("b.state = 'booked' AND s.ends_at > ?4 AND s.state <> 'cancelled'"),
        " AS not_marked
       FROM sessions AS s
       WHERE ",
        here!("s", there),
        " AND s.local_on BETWEEN ?2 AND ?3 AND s.state <> 'draft' AND s.ends_at <= ?5)
     SELECT service_id, instructor_id, month, weekday, local_time,
       count(*) FILTER (WHERE NOT is_private AND NOT is_off) AS classes,
       count(*) FILTER (WHERE is_private AND NOT is_off) AS private_sessions,
       coalesce(sum(places) FILTER (WHERE NOT (is_private OR is_off)), 0)::bigint AS places,
       coalesce(sum(visits) FILTER (WHERE NOT is_private), 0)::bigint AS class_visits,
       coalesce(sum(visits) FILTER (WHERE is_private), 0)::bigint AS private_visits,
       sum(no_shows)::bigint AS no_shows, sum(late_cancels)::bigint AS late_cancels,
       sum(not_marked)::bigint AS not_marked,
       count(*) FILTER (WHERE is_off AND NOT is_private) AS called_off
     FROM held WHERE NOT (is_private AND is_off AND late_cancels = 0)
     GROUP BY service_id, instructor_id, month, weekday, local_time
     ORDER BY service_id, instructor_id, month, weekday, local_time"
    ),
);

/// `CROSS JOIN` makes SQLite begin with the few imports, not with the visits of all of them.
const BROUGHT: &str = concat!(
    "SELECT coalesce(sum(v.outcome IN ('attended', 'unknown')), 0) AS visits,
       coalesce(sum(v.outcome = 'no_show'), 0) AS no_shows,
       coalesce(sum(v.outcome = 'late_cancelled'), 0) AS late_cancels
     FROM imports AS i CROSS JOIN past_visits AS v USING (import_id)
     WHERE ",
    here!("i"),
    " AND v.on_day BETWEEN ?2 AND ?3"
);

/// The clients whose first visit ever was in these days and studios, with whether they came again.
/// `?6` is how long they have for that, and `?7` is today. When the old system did not say how a
/// visit went, it was one.
macro_rules! first_visits {
    () => {
        concat!(
            "WITH began AS MATERIALIZED (
               SELECT person_id, on_day, service_id, instructor_id, is_brought,
                 min(on_day || local_time) AS moment
               FROM (
                 SELECT b.person_id, s.local_on AS on_day, s.local_time, s.service_id, ",
            lead!(),
            " AS instructor_id, 0 AS is_brought
                 FROM sessions AS s JOIN bookings AS b USING (session_id)
                 WHERE ",
            here!("s"),
            " AND s.local_on BETWEEN ?2 AND ?3 AND ",
            came!(),
            "    UNION ALL
                 SELECT v.person_id, v.on_day, '', NULL, NULL, 1
                 FROM imports AS i CROSS JOIN past_visits AS v USING (import_id)
                 WHERE ",
            here!("i"),
            " AND v.on_day BETWEEN ?2 AND ?3 AND v.outcome IN ('attended', 'unknown'))
               GROUP BY person_id),
             counted AS (
               SELECT began.*, date(on_day, ?6) AS last_chance,
                 EXISTS (
                   SELECT 1 FROM bookings AS b JOIN sessions AS s USING (session_id)
                   WHERE b.person_id = began.person_id AND ",
            came!(),
            "        AND s.local_on > began.on_day AND s.local_on <= date(began.on_day, ?6))
                 OR EXISTS (
                   SELECT 1 FROM past_visits AS v
                   WHERE v.person_id = began.person_id AND v.outcome IN ('attended', 'unknown')
                     AND v.on_day > began.on_day AND v.on_day <= date(began.on_day, ?6))
                   AS came_back
               FROM began
               WHERE NOT EXISTS (
                   SELECT 1 FROM bookings AS b JOIN sessions AS s USING (session_id)
                   WHERE b.person_id = began.person_id AND ",
            came!(),
            "        AND s.local_on || s.local_time < began.moment)
                 AND NOT EXISTS (
                   SELECT 1 FROM past_visits AS v
                   WHERE v.person_id = began.person_id AND v.outcome IN ('attended', 'unknown')
                     AND v.on_day < began.moment)),
             news AS (
               SELECT *, NOT came_back AND last_chance >= ?7 AS still_open FROM counted) "
        )
    };
}

/// The same. PostgreSQL needs to be told which row of a group is meant: the first visit.
macro_rules! first_visits_there {
    () => {
        concat!(
            "WITH began AS MATERIALIZED (
               SELECT DISTINCT ON (person_id) person_id, on_day, service_id, instructor_id,
                 is_brought, on_day || local_time AS moment
               FROM (
                 SELECT b.person_id, s.local_on AS on_day, s.local_time, s.service_id, ",
            lead!(),
            " AS instructor_id, 0 AS is_brought
                 FROM sessions AS s JOIN bookings AS b USING (session_id)
                 WHERE ",
            here!("s", there),
            " AND s.local_on BETWEEN ?2 AND ?3 AND ",
            came!(there),
            "    UNION ALL
                 SELECT v.person_id, v.on_day, '', NULL, NULL, 1
                 FROM imports AS i JOIN past_visits AS v USING (import_id)
                 WHERE ",
            here!("i", there),
            " AND v.on_day BETWEEN ?2 AND ?3 AND v.outcome IN ('attended', 'unknown')) AS held
               ORDER BY person_id, on_day || local_time),
             until AS (
               SELECT began.*, to_char(on_day::date + ?6::interval, 'YYYY-MM-DD') AS last_chance
               FROM began),
             counted AS (
               SELECT until.*,
                 EXISTS (
                   SELECT 1 FROM bookings AS b JOIN sessions AS s USING (session_id)
                   WHERE b.person_id = until.person_id AND ",
            came!(there),
            "        AND s.local_on > until.on_day AND s.local_on <= until.last_chance)
                 OR EXISTS (
                   SELECT 1 FROM past_visits AS v
                   WHERE v.person_id = until.person_id AND v.outcome IN ('attended', 'unknown')
                     AND v.on_day > until.on_day AND v.on_day <= until.last_chance)
                   AS came_back
               FROM until
               WHERE NOT EXISTS (
                   SELECT 1 FROM bookings AS b JOIN sessions AS s USING (session_id)
                   WHERE b.person_id = until.person_id AND ",
            came!(there),
            "        AND s.local_on || s.local_time < until.moment)
                 AND NOT EXISTS (
                   SELECT 1 FROM past_visits AS v
                   WHERE v.person_id = until.person_id AND v.outcome IN ('attended', 'unknown')
                     AND v.on_day < until.moment)),
             news AS (
               SELECT *, NOT came_back AND last_chance >= ?7 AS still_open FROM counted) "
        )
    };
}

const FIRST_VISITS: &str = two_texts!(
    sqlite: concat!(
        first_visits!(),
        "SELECT service_id, instructor_id, count(*) AS new_clients,
       sum(came_back) AS came_back, sum(still_open) AS still_open
     FROM news GROUP BY service_id, instructor_id, is_brought
     ORDER BY service_id, instructor_id"
    ),
    postgres: concat!(
        first_visits_there!(),
        "SELECT service_id, instructor_id, count(*) AS new_clients,
       count(*) FILTER (WHERE came_back) AS came_back,
       count(*) FILTER (WHERE still_open) AS still_open
     FROM news GROUP BY service_id, instructor_id, is_brought
     ORDER BY service_id, instructor_id"
    ),
);

/// Whether a membership ever ran.
macro_rules! ran {
    ($table:literal) => {
        concat!(
            $table,
            ".state <> 'pending' AND (",
            $table,
            ".end_on IS NULL OR ",
            $table,
            ".end_on > ",
            $table,
            ".started_on)"
        )
    };
}

/// Another membership `o` of the same client in these studios.
macro_rules! other {
    ($when:literal) => {
        concat!(
            "NOT EXISTS (SELECT 1 FROM memberships AS o WHERE o.person_id = m.person_id AND ",
            here!("o"),
            " AND ",
            ran!("o"),
            " AND ",
            $when,
            ")"
        )
    };
}

/// Had none the day before. Whoever changes to another membership did not join.
macro_rules! joined {
    () => {
        concat!(
            "SELECT m.person_id, m.started_on AS on_day FROM memberships AS m WHERE ",
            here!("m"),
            " AND m.started_on BETWEEN ?2 AND ?3 AND ",
            ran!("m"),
            " AND ",
            other!(
                "o.started_on < m.started_on AND (o.end_on IS NULL OR o.end_on >= m.started_on)"
            )
        )
    };
}

/// On the first day without one: `end_on` is the day after the last.
macro_rules! left {
    () => {
        concat!(
            "SELECT m.person_id, m.end_on AS on_day FROM memberships AS m WHERE ",
            here!("m"),
            " AND m.end_on BETWEEN ?2 AND ?3 AND ",
            ran!("m"),
            " AND ",
            other!("o.started_on <= m.end_on AND (o.end_on IS NULL OR o.end_on > m.end_on)")
        )
    };
}

const MEMBERS: &str = concat!(
    "SELECT (SELECT count(DISTINCT person_id) FROM (",
    joined!(),
    ")) AS joined, (SELECT count(DISTINCT person_id) FROM (",
    left!(),
    ")) AS left_us,
       (SELECT count(DISTINCT m.person_id) FROM memberships AS m WHERE ",
    here!("m"),
    " AND ",
    ran!("m"),
    " AND m.started_on <= ?3 AND (m.end_on IS NULL OR m.end_on > ?3)) AS at_end"
);

/// The first or last day of the visits that a pass `e` paid for.
macro_rules! used {
    ($which:literal) => {
        concat!(
            "(SELECT ",
            $which,
            "(s.local_on) FROM bookings AS b JOIN sessions AS s USING (session_id)
              WHERE b.booking_id IN (SELECT u.booking_id FROM entitlement_uses AS u
                WHERE u.entitlement_id = e.entitlement_id
                GROUP BY u.booking_id HAVING sum(u.uses) > 0))"
        )
    };
}

/// Passes with the day they were over, `on_day`, and whether they can still be used. `?4` is today,
/// and `?5` is how far the clock is ahead of UTC, for visits that staff took off by hand. Only the
/// passes of people after `?6`, up to `?7`. The day is
/// missing where a pass came here with no visits left. The last good day is that of
/// `openmind_core::pass::Window::until`. The made-up year in the tests holds the two together.
/// Without `MATERIALIZED`, SQLite would look up the visits of each pass again for every column.
macro_rules! passes {
    () => {
        concat!(
            "WITH spent AS MATERIALIZED (
               SELECT e.*, p.kind, p.terms_json ->> '$.valid.lasts.type' AS lasts,
                 p.terms_json ->> '$.valid.lasts.count' AS span,
                 iif(e.starts_on IS NULL, ",
            used!("min"),
            ", NULL) AS first_used,
                 iif(e.uses_granted <= (SELECT coalesce(sum(u.uses), 0)
                     FROM entitlement_uses AS u WHERE u.entitlement_id = e.entitlement_id),
                   max(coalesce(",
            used!("max"),
            ", ''), coalesce((SELECT date((max(u.at) + ?5) / 1000, 'unixepoch')
                     FROM entitlement_uses AS u WHERE u.entitlement_id = e.entitlement_id
                       AND u.reason = 'adjustment' AND u.uses > 0), '')), NULL) AS emptied
               FROM entitlements AS e JOIN products AS p USING (product_id)
               WHERE e.state <> 'void' AND p.kind NOT IN ('drop_in', 'membership')
                 AND e.person_id > ?6 AND e.person_id <= ?7
                 AND (e.expires_on IS NULL OR e.expires_on >= ?2)),
             lasting AS MATERIALIZED (
               SELECT *, CASE
                   WHEN state = 'paused' THEN NULL
                   WHEN starts_on IS NOT NULL THEN expires_on
                   WHEN lasts = 'days' THEN date(first_used, '+' || span || ' days')
                   WHEN lasts = 'months' THEN min(date(first_used, '+' || span || ' months'),
                     date(first_used, 'start of month', '+1 months', '+' || span || ' months',
                       '-1 days'))
                 END AS last_day
               FROM spent),
             known AS MATERIALIZED (
               SELECT person_id, merchant_id, entitlement_id, source, source_id, kind,
                 CASE WHEN emptied IS NOT NULL
                     THEN min(coalesce(last_day, '9999-12-31'), nullif(emptied, ''))
                   WHEN last_day < ?4 THEN last_day END AS on_day,
                 emptied IS NULL AND coalesce(last_day >= ?4, 1) AS is_open
               FROM lasting)"
        )
    };
}

/// The same for `PostgreSQL`, whose months end on their last day by themselves.
macro_rules! passes_there {
    () => {
        concat!(
            "WITH spent AS MATERIALIZED (
               SELECT e.*, p.kind, p.terms_json::jsonb #>> '{valid,lasts,type}' AS lasts,
                 p.terms_json::jsonb #>> '{valid,lasts,count}' AS span,
                 CASE WHEN e.starts_on IS NULL THEN ",
            used!("min"),
            " END AS first_used,
                 CASE WHEN e.uses_granted <= (SELECT coalesce(sum(u.uses), 0)
                     FROM entitlement_uses AS u WHERE u.entitlement_id = e.entitlement_id)
                   THEN greatest(coalesce(",
            used!("max"),
            ", ''), coalesce((SELECT to_char(to_timestamp((max(u.at) + ?5) / 1000)
                       AT TIME ZONE 'UTC', 'YYYY-MM-DD')
                     FROM entitlement_uses AS u WHERE u.entitlement_id = e.entitlement_id
                       AND u.reason = 'adjustment' AND u.uses > 0), '')) END AS emptied
               FROM entitlements AS e JOIN products AS p USING (product_id)
               WHERE e.state <> 'void' AND p.kind NOT IN ('drop_in', 'membership')
                 AND e.person_id > ?6 AND e.person_id <= ?7
                 AND (e.expires_on IS NULL OR e.expires_on >= ?2)),
             lasting AS MATERIALIZED (
               SELECT *, CASE
                   WHEN state = 'paused' THEN NULL
                   WHEN starts_on IS NOT NULL THEN expires_on
                   WHEN lasts IN ('days', 'months')
                     THEN to_char(first_used::date + (span || ' ' || lasts)::interval, 'YYYY-MM-DD')
                 END AS last_day
               FROM spent),
             known AS MATERIALIZED (
               SELECT person_id, merchant_id, entitlement_id, source, source_id, kind,
                 CASE WHEN emptied <> '' THEN least(coalesce(last_day, '9999-12-31'), emptied)
                   WHEN emptied IS NULL AND last_day < ?4 THEN last_day END AS on_day,
                 emptied IS NULL AND coalesce(last_day >= ?4, true) AS is_open
               FROM lasting)"
        )
    };
}

/// The clients whose pack was over in these days, with no membership or other pass that lasted
/// longer. A single visit is no pass. It counts for the studio of its last visit. One that was never
/// used counts for the studio that sold it or brought it over, else for that of the client, else for
/// all of its seller.
macro_rules! pass_ended {
    ($passes:expr, $import:literal, $wanted:expr) => {
        concat!(
            $passes,
            ",
             gone AS MATERIALIZED (
               SELECT done.* FROM known AS done
               WHERE done.kind = 'pack' AND done.on_day BETWEEN ?2 AND ?3
                 AND NOT EXISTS (SELECT 1 FROM memberships AS o WHERE o.person_id = done.person_id
                   AND ",
            ran!("o"),
            "      AND (o.end_on IS NULL OR o.end_on > done.on_day))
                 AND NOT EXISTS (SELECT 1 FROM known AS n WHERE n.person_id = done.person_id
                   AND (n.is_open OR n.on_day > done.on_day))),
             placed AS MATERIALIZED (
               SELECT gone.person_id, gone.merchant_id, gone.on_day, coalesce(
                 (SELECT s.studio_id FROM bookings AS b JOIN sessions AS s USING (session_id)
                  WHERE b.booking_id IN (SELECT u.booking_id FROM entitlement_uses AS u
                    WHERE u.entitlement_id = gone.entitlement_id
                    GROUP BY u.booking_id HAVING sum(u.uses) > 0)
                  ORDER BY s.starts_at DESC LIMIT 1),
                 (SELECT o.studio_id FROM order_lines JOIN orders AS o USING (order_id)
                  WHERE gone.source = 'order' AND order_line_id = gone.source_id),
                 (SELECT i.studio_id FROM imports AS i WHERE gone.source = 'import'
                    AND i.import_id = ",
            $import,
            "),
                 (SELECT home_studio_id FROM people WHERE person_id = gone.person_id)) AS studio_id
               FROM gone),
             wanted AS (",
            $wanted,
            "),
             lost AS (
               SELECT person_id, on_day FROM placed
               WHERE studio_id IN (SELECT studio_id FROM wanted)
                 OR (studio_id IS NULL AND merchant_id IN (
                   SELECT t.merchant_id FROM studios AS t
                   WHERE t.studio_id IN (SELECT studio_id FROM wanted)))) "
        )
    };
}

macro_rules! studios_here {
    () => {
        "SELECT value AS studio_id FROM json_each(?1)"
    };
}

macro_rules! studios_there {
    () => {
        "SELECT json_array_elements_text(?1::json) AS studio_id"
    };
}

macro_rules! ended_here {
    () => {
        pass_ended!(
            passes!(),
            "substr(gone.source_id, 1, instr(gone.source_id, '/') - 1)",
            studios_here!()
        )
    };
}

macro_rules! ended_there {
    () => {
        pass_ended!(
            passes_there!(),
            "split_part(gone.source_id, '/', 1)",
            studios_there!()
        )
    };
}

const WITHOUT_A_PASS: &str = two_texts!(
    sqlite: concat!(
        ended_here!(),
        "SELECT count(DISTINCT person_id) AS people FROM lost"
    ),
    postgres: concat!(
        ended_there!(),
        "SELECT count(DISTINCT person_id) AS people FROM lost"
    ),
);

/// One row for each day with sessions or with visits from before. Eight of those are read as fast as
/// one session with its bookings.
macro_rules! busy_days {
    ($wanted:expr, $join:literal, $size:literal) => {
        concat!(
            "WITH wanted AS (",
            $wanted,
            ")
             SELECT on_day, ",
            $size,
            " AS size FROM (
               SELECT local_on AS on_day, count(*) AS size FROM sessions
               WHERE studio_id IN (SELECT studio_id FROM wanted) AND local_on BETWEEN ?2 AND ?3
               GROUP BY local_on
               UNION ALL
               SELECT v.on_day, (count(*) + 7) / 8 AS size
               FROM imports AS i ",
            $join,
            " past_visits AS v ON v.import_id = i.import_id
               WHERE i.studio_id IN (SELECT studio_id FROM wanted) AND v.on_day BETWEEN ?2 AND ?3
               GROUP BY v.on_day) AS days
             GROUP BY on_day"
        )
    };
}

const BUSY_DAYS: &str = two_texts!(
    sqlite: busy_days!(studios_here!(), "CROSS JOIN", "sum(size)"),
    postgres: busy_days!(studios_there!(), "JOIN", "sum(size)::bigint"),
);

const SOME_HOLDERS: &str = "
    SELECT max(person_id) AS last, count(*) AS passes FROM (
      SELECT person_id FROM entitlements WHERE person_id > ? ORDER BY person_id LIMIT ?) AS held";

/// Before and after every id.
const FIRST: &str = "";
const LAST: &str = "z";

/// One page of people, from a statement with their id, how often, and the day.
macro_rules! page {
    ($with:expr, $from:expr, $day:literal, $person:literal, $most:literal) => {
        concat!(
            $with,
            "SELECT p.person_id, p.given_name, p.family_name, x.times, x.on_day
             FROM (SELECT person_id, count(*) AS times, max(on_day) AS on_day FROM (",
            $from,
            ") GROUP BY person_id) AS x JOIN people AS p USING (person_id)
             WHERE ",
            $day,
            " IS NULL OR (x.on_day, x.person_id) < (",
            $day,
            ", ",
            $person,
            ") ORDER BY x.on_day DESC, x.person_id DESC LIMIT ",
            $most
        )
    };
}

/// `?6` is the service and `?7` the instructor.
macro_rules! of_sessions {
    ($which:expr) => {
        page!(
            "",
            visited!($which, here!("s"), "?4", "?6", "?7"),
            "?8",
            "?9",
            "?10"
        )
    };
    ($which:expr, there) => {
        page!(
            "",
            visited!(
                $which,
                here!("s", there),
                "?4::bigint",
                "?6::text",
                "?7::text"
            ),
            "?8::text",
            "?9",
            "?10"
        )
    };
}

macro_rules! visited {
    ($which:expr, $here:expr, $settled:literal, $service:literal, $instructor:literal) => {
        concat!(
            "SELECT b.person_id, s.local_on AS on_day
                 FROM sessions AS s JOIN bookings AS b USING (session_id)
                 WHERE ",
            $here,
            " AND s.local_on BETWEEN ?2 AND ?3 AND s.ends_at <= ?5 AND (",
            $service,
            " IS NULL OR s.service_id = ?6)
                   AND (",
            $instructor,
            " IS NULL OR ",
            lead!(),
            " = ?7) AND ",
            $settled,
            " IS NOT NULL AND ",
            $which
        )
    };
}

/// Visits in both kinds of database, and only those that are so.
macro_rules! of_visits {
    ($so:literal) => {
        two_texts!(
            sqlite: of_sessions!(concat!(came!(), $so)),
            postgres: of_sessions!(concat!(came!(there), $so), there),
        )
    };
}

macro_rules! of_news {
    ($which:literal) => {
        two_texts!(
            sqlite: page!(
                first_visits!(),
                concat!(
                    "SELECT person_id, on_day FROM news
                 WHERE (?8 IS NULL OR service_id = ?8) AND (?9 IS NULL OR instructor_id = ?9) AND ",
                    $which
                ),
                "?10",
                "?11",
                "?12"
            ),
            postgres: page!(
                first_visits_there!(),
                concat!(
                    "SELECT person_id, on_day FROM news
                 WHERE (?8::text IS NULL OR service_id = ?8)
                   AND (?9::text IS NULL OR instructor_id = ?9) AND ",
                    $which
                ),
                "?10::text",
                "?11",
                "?12"
            ),
        )
    };
}

macro_rules! of_members {
    ($from:expr) => {
        page!("", $from, "?4", "?5", "?6")
    };
}

macro_rules! of_passes {
    ($ended:expr, $day:literal) => {
        page!(
            $ended,
            "SELECT person_id, on_day FROM lost",
            $day,
            "?9",
            "?10"
        )
    };
}

const OF_PASSES: &str = two_texts!(
    sqlite: of_passes!(ended_here!(), "?8"),
    postgres: of_passes!(ended_there!(), "?8::text"),
);

/// What a statement about people needs besides the days.
enum Given {
    Sessions(&'static str),
    News(&'static str),
    Members(&'static str),
    Passes(&'static str),
}

fn statement(number: PeopleBehind) -> Given {
    match number {
        PeopleBehind::Visits => Given::Sessions(of_visits!("")),
        PeopleBehind::ClassVisits => {
            Given::Sessions(of_visits!(" AND s.appointment_option_id IS NULL"))
        }
        PeopleBehind::PrivateVisits => {
            Given::Sessions(of_visits!(" AND s.appointment_option_id IS NOT NULL"))
        }
        PeopleBehind::NoShows => Given::Sessions(of_sessions!(
            "b.state = 'no_show' AND s.state <> 'cancelled'"
        )),
        PeopleBehind::LateCancels => Given::Sessions(of_sessions!(late!())),
        PeopleBehind::NewClients => Given::News(of_news!("TRUE")),
        PeopleBehind::CameBack => Given::News(of_news!("came_back")),
        PeopleBehind::DidNotComeBack => Given::News(of_news!("NOT came_back AND NOT still_open")),
        PeopleBehind::StillOpen => Given::News(of_news!("still_open")),
        PeopleBehind::MembersJoined => Given::Members(of_members!(joined!())),
        PeopleBehind::MembersLeft => Given::Members(of_members!(left!())),
        PeopleBehind::PassEnded => Given::Passes(OF_PASSES),
    }
}

fn day(day: Date) -> SqlValue {
    SqlValue::Text(day.to_string())
}

fn studios_and_days(asked: Asked<'_>) -> Result<Vec<SqlValue>, DbFault> {
    let (from, until) = (asked.days.from(), asked.days.until());
    Ok(vec![as_json(asked.studios)?, day(from), day(until)])
}

/// `?1` to `?5` where sessions count.
fn sessions(asked: Asked<'_>) -> Result<Vec<SqlValue>, DbFault> {
    let mut given = studios_and_days(asked)?;
    given.extend([settled(asked), at(asked.now)]);
    Ok(given)
}

/// `?1` to `?7` where first visits count.
fn news(asked: Asked<'_>) -> Result<Vec<SqlValue>, DbFault> {
    let mut given = sessions(asked)?;
    let within = format!("+{COMES_BACK_WITHIN} days");
    given.extend([SqlValue::Text(within), day(asked.today)]);
    Ok(given)
}

/// `?1` to `?7` where passes count.
fn passes(asked: Asked<'_>, holders: Holders<'_>) -> Result<Vec<SqlValue>, DbFault> {
    let mut given = studios_and_days(asked)?;
    given.extend([
        day(asked.today),
        asked.ahead_ms.into(),
        holders.after.map_or(FIRST, Id::as_str).into(),
        holders.until.map_or(LAST, Id::as_str).into(),
    ]);
    Ok(given)
}

fn settled(asked: Asked<'_>) -> SqlValue {
    at(asked.now.checked_sub(TO_SET_RIGHT).unwrap_or(asked.now))
}

fn attendance(row: &dyn Row) -> Result<AttendanceRow, DbFault> {
    Ok(AttendanceRow {
        service: parsed(row, "service_id")?,
        instructor: maybe_parsed(row, "instructor_id")?,
        month: parsed(row, "month")?,
        weekday: number(row, "weekday")?,
        time: parsed(row, "local_time")?,
        counts: AttendanceCounts {
            classes: number(row, "classes")?,
            private_sessions: number(row, "private_sessions")?,
            places: number(row, "places")?,
            class_visits: number(row, "class_visits")?,
            private_visits: number(row, "private_visits")?,
            no_shows: number(row, "no_shows")?,
            late_cancels: number(row, "late_cancels")?,
            not_marked: number(row, "not_marked")?,
            called_off: number(row, "called_off")?,
        },
    })
}

fn first_visit(row: &dyn Row) -> Result<FirstVisitRow, DbFault> {
    Ok(FirstVisitRow {
        service: maybe_parsed(row, "service_id")?,
        instructor: maybe_parsed(row, "instructor_id")?,
        counts: FirstVisitCounts {
            new_clients: number(row, "new_clients")?,
            came_back: number(row, "came_back")?,
            still_open: number(row, "still_open")?,
        },
    })
}

fn person(row: &dyn Row) -> Result<BehindRow, DbFault> {
    Ok(BehindRow {
        person: parsed(row, "person_id")?,
        name: PersonName {
            given: row.text("given_name")?,
            family: row.text("family_name")?,
        },
        times: number(row, "times")?,
        on_day: parsed(row, "on_day")?,
    })
}

impl<S: Sql> ReportRepo for SqlRepos<'_, S> {
    fn busy_days(
        &self,
        studios: &[Id<Studio>],
        days: Days,
    ) -> Result<BTreeMap<Date, u32>, DbFault> {
        let given = [as_json(studios)?, day(days.from()), day(days.until())];
        let found = self.0.rows(BUSY_DAYS, &given, |row| {
            Ok((parsed(row, "on_day")?, number(row, "size")?))
        })?;
        Ok(found.into_iter().collect())
    }

    fn some_holders(
        &self,
        after: Option<&Id<Person>>,
        passes: u32,
    ) -> Result<Option<HoldersUntil>, DbFault> {
        let after = after.map_or(FIRST, Id::as_str);
        let given = [after.into(), i64::from(passes).into()];
        let found = self.0.rows(SOME_HOLDERS, &given, |row| {
            let passes = number(row, "passes")?;
            let last = maybe_parsed(row, "last")?;
            Ok(last.map(|person| HoldersUntil { person, passes }))
        })?;
        Ok(first(found).flatten())
    }

    fn attendance(&self, asked: Asked<'_>) -> Result<Vec<AttendanceRow>, DbFault> {
        self.0.rows(ATTENDANCE, &sessions(asked)?, attendance)
    }

    fn brought(&self, asked: Asked<'_>) -> Result<Brought, DbFault> {
        let found = self.0.rows(BROUGHT, &studios_and_days(asked)?, |row| {
            Ok(Brought {
                visits: number(row, "visits")?,
                no_shows: number(row, "no_shows")?,
                late_cancels: number(row, "late_cancels")?,
            })
        })?;
        Ok(first(found).unwrap_or_default())
    }

    fn first_visits(&self, asked: Asked<'_>) -> Result<Vec<FirstVisitRow>, DbFault> {
        self.0.rows(FIRST_VISITS, &news(asked)?, first_visit)
    }

    fn members(&self, asked: Asked<'_>) -> Result<Members, DbFault> {
        let found = self.0.rows(MEMBERS, &studios_and_days(asked)?, |row| {
            Ok(Members {
                joined: number(row, "joined")?,
                left: number(row, "left_us")?,
                at_end: number(row, "at_end")?,
            })
        })?;
        Ok(first(found).unwrap_or_default())
    }

    fn without_a_pass(&self, asked: Asked<'_>, holders: Holders<'_>) -> Result<u32, DbFault> {
        let given = passes(asked, holders)?;
        let found = self
            .0
            .rows(WITHOUT_A_PASS, &given, |row| number(row, "people"))?;
        Ok(first(found).unwrap_or_default())
    }

    fn people(&self, asked: Asked<'_>, behind: Behind<'_>) -> Result<Vec<BehindRow>, DbFault> {
        let filter = [
            behind.service.map(Id::as_str).into(),
            behind.instructor.map(Id::as_str).into(),
        ];
        let (statement, mut given) = match statement(behind.number) {
            Given::Sessions(statement) => (statement, [sessions(asked)?, filter.into()].concat()),
            Given::News(statement) => (statement, [news(asked)?, filter.into()].concat()),
            Given::Members(statement) => (statement, studios_and_days(asked)?),
            Given::Passes(statement) => (statement, passes(asked, behind.holders)?),
        };
        let after_day = behind.after.map(|(on_day, _)| on_day.to_string());
        given.extend([
            after_day.as_deref().into(),
            behind.after.map(|(_, person)| person.as_str()).into(),
            i64::from(behind.most).into(),
        ]);
        self.0.rows(statement, &given, person)
    }
}
