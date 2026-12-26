//! What reports count, straight from the bookings, memberships and passes.
//!
//! In every statement `?1` are the studios, and `?2` to `?3` the days. A place that nobody marked
//! counts as a visit from `?4` on, a day after the end, because only a studio that marks nobody
//! leaves it so.

use jiff::civil::Date;
use openmind_core::booking::TO_SET_RIGHT;
use openmind_core::id::Id;
use openmind_core::report::{AttendanceCounts, COMES_BACK_WITHIN, FirstVisitCounts, PeopleBehind};
use openmind_ports::database::{DbFault, Row, Sql, SqlValue};
use openmind_ports::repos::people::PersonName;
use openmind_ports::repos::reports::{
    Asked, AttendanceRow, Behind, BehindRow, Brought, FirstVisitRow, Members, ReportRepo,
};

use super::SqlRepos;
use crate::columns::{as_json, at, first, maybe_parsed, number, parsed};

macro_rules! here {
    ($table:literal) => {
        concat!($table, ".studio_id IN (SELECT value FROM json_each(?1))")
    };
}

/// Whether the booking `b` of the session `s` was a visit.
macro_rules! came {
    () => {
        "(b.state = 'attended' OR (b.state = 'booked' AND s.ends_at <= ?4
           AND s.state IN ('open', 'finished')))"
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

/// `?5` is now.
const ATTENDANCE: &str = concat!(
    "WITH held AS (
       SELECT s.service_id, ",
    lead!(),
    " AS instructor_id, substr(s.local_on, 1, 7) || '-01' AS month,
         (strftime('%w', s.local_on) + 6) % 7 AS weekday, s.local_time,
         s.appointment_option_id IS NOT NULL AS is_private,
         s.capacity + s.online_capacity AS places, ",
    bookings!(came!()),
    " AS visits, ",
    bookings!("b.state = 'no_show'"),
    " AS no_shows, ",
    bookings!("b.state = 'late_cancelled'"),
    " AS late_cancels, ",
    bookings!("b.state = 'booked' AND s.ends_at > ?4"),
    " AS not_marked, 0 AS called_off
       FROM sessions AS s
       WHERE ",
    here!("s"),
    " AND s.local_on BETWEEN ?2 AND ?3 AND s.state IN ('open', 'finished') AND s.ends_at <= ?5
       UNION ALL
       SELECT s.service_id, ",
    lead!(),
    ", substr(s.local_on, 1, 7) || '-01', (strftime('%w', s.local_on) + 6) % 7, s.local_time,
         0, 0, 0, 0, 0, 0, 1
       FROM sessions AS s
       WHERE ",
    here!("s"),
    " AND s.local_on BETWEEN ?2 AND ?3 AND s.state = 'cancelled' AND s.ends_at <= ?5
         AND s.appointment_option_id IS NULL)
     SELECT service_id, instructor_id, month, weekday, local_time,
       sum(NOT is_private AND NOT called_off) AS classes, sum(is_private) AS private_sessions,
       sum(iif(is_private, 0, places)) AS places,
       sum(iif(is_private, 0, visits)) AS class_visits,
       sum(iif(is_private, visits, 0)) AS private_visits,
       sum(no_shows) AS no_shows, sum(late_cancels) AS late_cancels,
       sum(not_marked) AS not_marked, sum(called_off) AS called_off
     FROM held GROUP BY service_id, instructor_id, month, weekday, local_time
     ORDER BY service_id, instructor_id, month, weekday, local_time"
);

const BROUGHT: &str = concat!(
    "SELECT coalesce(sum(v.outcome = 'attended'), 0) AS visits,
       coalesce(sum(v.outcome = 'no_show'), 0) AS no_shows,
       coalesce(sum(v.outcome = 'late_cancelled'), 0) AS late_cancels
     FROM imports AS i JOIN past_visits AS v USING (import_id)
     WHERE ",
    here!("i"),
    " AND v.on_day BETWEEN ?2 AND ?3"
);

/// The clients whose first visit ever was in these days and studios, with whether they came again.
/// `?5` is how long they have for that, and `?6` is today. When the old system did not say how a
/// visit went, the client still was one before.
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
                 FROM imports AS i JOIN past_visits AS v USING (import_id)
                 WHERE ",
            here!("i"),
            " AND v.on_day BETWEEN ?2 AND ?3 AND v.outcome IN ('attended', 'unknown'))
               GROUP BY person_id),
             counted AS (
               SELECT began.*, date(on_day, ?5) AS last_chance,
                 EXISTS (
                   SELECT 1 FROM bookings AS b JOIN sessions AS s USING (session_id)
                   WHERE b.person_id = began.person_id AND ",
            came!(),
            "        AND s.local_on > began.on_day AND s.local_on <= date(began.on_day, ?5))
                 OR EXISTS (
                   SELECT 1 FROM past_visits AS v
                   WHERE v.person_id = began.person_id AND v.outcome = 'attended'
                     AND v.on_day > began.on_day AND v.on_day <= date(began.on_day, ?5))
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
               SELECT *, NOT came_back AND last_chance >= ?6 AS still_open FROM counted) "
        )
    };
}

const FIRST_VISITS: &str = concat!(
    first_visits!(),
    "SELECT service_id, instructor_id, count(*) AS new_clients,
       sum(came_back) AS came_back, sum(still_open) AS still_open
     FROM news GROUP BY service_id, instructor_id, is_brought
     ORDER BY service_id, instructor_id"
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

/// The clients whose pack was over in these days, with no membership now and no pass that lasted
/// longer. A single visit is no pass. It counts for the studio of its last visit, or, if it was never
/// used, for the one that sold it.
macro_rules! pass_ended {
    () => {
        concat!(
            "SELECT e.person_id, x.on_day
             FROM pass_ends AS x JOIN entitlements AS e USING (entitlement_id)
             JOIN products AS p USING (product_id)
             WHERE x.on_day BETWEEN ?2 AND ?3 AND p.kind = 'pack' AND coalesce(
                 (SELECT s.studio_id FROM entitlement_uses AS u JOIN bookings AS b USING (booking_id)
                    JOIN sessions AS s USING (session_id)
                  WHERE u.entitlement_id = e.entitlement_id AND u.uses > 0
                  ORDER BY s.starts_at DESC LIMIT 1),
                 (SELECT o.studio_id FROM order_lines JOIN orders AS o USING (order_id)
                  WHERE e.source = 'order' AND order_line_id = e.source_id))
               IN (SELECT value FROM json_each(?1))
               AND NOT EXISTS (SELECT 1 FROM memberships AS m WHERE m.person_id = e.person_id
                 AND m.state NOT IN ('pending', 'ended'))
               AND NOT EXISTS (
                 SELECT 1 FROM entitlements AS n JOIN products AS q USING (product_id)
                 LEFT JOIN pass_ends AS y USING (entitlement_id)
                 WHERE n.person_id = e.person_id AND n.state <> 'void' AND q.kind <> 'drop_in'
                   AND (y.on_day IS NULL OR y.on_day > x.on_day))"
        )
    };
}

const WITHOUT_A_PASS: &str = concat!(
    "SELECT count(DISTINCT person_id) AS people FROM (",
    pass_ended!(),
    ")"
);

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

/// `?5` is now, `?6` the service and `?7` the instructor.
macro_rules! of_sessions {
    ($which:expr) => {
        page!(
            "",
            concat!(
                "SELECT b.person_id, s.local_on AS on_day
                 FROM sessions AS s JOIN bookings AS b USING (session_id)
                 WHERE ",
                here!("s"),
                " AND s.local_on BETWEEN ?2 AND ?3 AND s.state IN ('open', 'finished')
                   AND s.ends_at <= ?5 AND (?6 IS NULL OR s.service_id = ?6)
                   AND (?7 IS NULL OR ",
                lead!(),
                " = ?7) AND ?4 IS NOT NULL AND ",
                $which
            ),
            "?8",
            "?9",
            "?10"
        )
    };
}

macro_rules! of_news {
    ($which:literal) => {
        page!(
            first_visits!(),
            concat!(
                "SELECT person_id, on_day FROM news
                 WHERE (?7 IS NULL OR service_id = ?7) AND (?8 IS NULL OR instructor_id = ?8) AND ",
                $which
            ),
            "?9",
            "?10",
            "?11"
        )
    };
}

macro_rules! of_studios {
    ($from:expr) => {
        page!("", $from, "?4", "?5", "?6")
    };
}

/// What a statement about people needs besides the days.
enum Given {
    Sessions(&'static str),
    News(&'static str),
    Studios(&'static str),
}

fn statement(number: PeopleBehind) -> Given {
    match number {
        PeopleBehind::Visits => Given::Sessions(of_sessions!(came!())),
        PeopleBehind::NoShows => Given::Sessions(of_sessions!("b.state = 'no_show'")),
        PeopleBehind::LateCancels => Given::Sessions(of_sessions!("b.state = 'late_cancelled'")),
        PeopleBehind::NewClients => Given::News(of_news!("1")),
        PeopleBehind::CameBack => Given::News(of_news!("came_back")),
        PeopleBehind::DidNotComeBack => Given::News(of_news!("NOT came_back AND NOT still_open")),
        PeopleBehind::StillOpen => Given::News(of_news!("still_open")),
        PeopleBehind::MembersJoined => Given::Studios(of_studios!(joined!())),
        PeopleBehind::MembersLeft => Given::Studios(of_studios!(left!())),
        PeopleBehind::PassEnded => Given::Studios(of_studios!(pass_ended!())),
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

/// `?1` to `?6` where first visits count.
fn news(asked: Asked<'_>) -> Result<Vec<SqlValue>, DbFault> {
    let mut given = studios_and_days(asked)?;
    let within = format!("+{COMES_BACK_WITHIN} days");
    given.extend([settled(asked), SqlValue::Text(within), day(asked.today)]);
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

    fn without_a_pass(&self, asked: Asked<'_>) -> Result<u32, DbFault> {
        let given = studios_and_days(asked)?;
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
            Given::Studios(statement) => (statement, studios_and_days(asked)?),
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
