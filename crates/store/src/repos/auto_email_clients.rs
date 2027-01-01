//! Who may be due for an email that sends itself, and what decides about it.
//!
//! First only who is worth a look, some at a time, and then each of them alone. In one go it would take
//! long at a large studio, and nobody could book meanwhile.

use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::Offset;
use openmind_core::auto_email::{ClientFacts, LastPass, Visits, days_from};
use openmind_core::consent::ConsentState;
use openmind_core::id::{Id, Pass, Person, Studio};
use openmind_core::pass::{PassState, UsedDays, Window};
use openmind_core::product::ProductTerms;
use openmind_core::sign_in::after;
use openmind_ports::database::{DbFault, Row, Sql, SqlValue};
use openmind_ports::repos::auto_emails::{AmongClients, Near, NearClient};

use super::SqlRepos;
use super::auto_emails::day;
use super::passes::lasts;
use crate::columns::{chosen, first, json, maybe_parsed, parsed, time};

/// How long a class can still be marked after it ended. Then whoever was not marked as missing came.
const SURE_AFTER: jiff::SignedDuration = jiff::SignedDuration::from_hours(24);

/// Whoever came first, or last, between two days also came between them, and that is quick to find.
/// `|| ''` keeps `SQLite` from going through the people instead of the days.
const CAME_BETWEEN: &str = "SELECT DISTINCT person_id FROM (
       SELECT b.person_id FROM sessions AS s JOIN bookings AS b USING (session_id)
       WHERE s.studio_id IN (SELECT studio_id FROM studios) AND s.local_on BETWEEN ?1 AND ?2
       UNION ALL
       SELECT p.person_id FROM past_visits AS p
       WHERE p.import_id IN (SELECT import_id FROM imports) AND p.on_day BETWEEN ?1 AND ?2
     ) AS came
     WHERE person_id || '' > ?3 ORDER BY person_id LIMIT ?4";

/// Counted without a look at who missed a class, so there may be some too many.
const CAME_OFTEN: &str = "SELECT person_id FROM (
       SELECT b.person_id FROM sessions AS s JOIN bookings AS b USING (session_id)
       WHERE s.studio_id IN (SELECT studio_id FROM studios) AND s.local_on BETWEEN ?1 AND ?2
       UNION ALL
       SELECT p.person_id FROM past_visits AS p
       WHERE p.import_id IN (SELECT import_id FROM imports) AND p.on_day BETWEEN ?1 AND ?2
     ) AS came
     WHERE person_id || '' > ?3 GROUP BY person_id HAVING count(*) >= ?5
     ORDER BY person_id LIMIT ?4";

/// Of a pass that begins with its first visit the end is only known by looking at it.
const PASS_MAY_END: &str = "SELECT DISTINCT person_id FROM entitlements
     WHERE (starts_on IS NULL OR expires_on BETWEEN ?1 AND ?2) AND person_id > ?3
       AND merchant_id = ?5 AND state IN ('active', ?6)
     ORDER BY person_id LIMIT ?4";

/// Whoever shares an address with someone who said no has said nothing else, or no too.
const WHO: &str = "SELECT p.home_studio_id,
       (SELECT said.state FROM consents AS said WHERE said.person_id = p.person_id
          AND said.channel = 'email' AND said.purpose = 'marketing') AS said,
       (SELECT count(*) FROM contact_points AS theirs
        JOIN consents AS no ON no.person_id = theirs.person_id AND no.channel = 'email'
          AND no.purpose = 'marketing' AND no.state = 'refused'
        WHERE theirs.kind = 'email' AND theirs.value IN (
            SELECT own.value FROM contact_points AS own
            WHERE own.person_id = p.person_id AND own.kind = 'email')
          AND theirs.contact_point_id = (
            SELECT chosen.contact_point_id FROM contact_points AS chosen
            WHERE chosen.person_id = no.person_id AND chosen.kind = 'email'
            ORDER BY chosen.is_primary DESC, chosen.sign_in DESC LIMIT 1)) AS refusals,
       (SELECT count(*) FROM message_wishes AS wish
        WHERE wish.person_id = p.person_id AND wish.what = 'no_we_miss_you') AS pauses,
       (SELECT count(*) FROM import_rows AS r JOIN imports AS i USING (import_id)
        WHERE r.our_id = p.person_id AND r.part = 'people' AND i.state <> 'undone') AS brought_over,
       (SELECT count(*) FROM memberships AS m
        WHERE m.person_id = p.person_id AND m.merchant_id = ?2
          AND m.state IN ('active', 'frozen', 'past_due', 'ending')) AS memberships,
       (SELECT CASE WHEN c.value IN (SELECT address FROM returned_mail) THEN 0 ELSE 1 END
        FROM contact_points AS c WHERE c.person_id = p.person_id AND c.kind = 'email'
        ORDER BY c.is_primary DESC, c.sign_in DESC LIMIT 1) AS has_mailbox
     FROM people AS p WHERE p.person_id = ?1 AND p.state = 'active'";

const BOOKINGS: &str = "SELECT s.studio_id, b.state, s.starts_at, s.ends_at, s.local_on
     FROM bookings AS b JOIN sessions AS s USING (session_id)
     WHERE b.person_id = ? AND s.state <> 'cancelled'
       AND b.state IN ('attended', 'booked', 'held', 'offered', 'waitlisted')";

/// From before the move. They have no hour.
const PAST_VISITS: &str = "SELECT i.studio_id, p.on_day
     FROM past_visits AS p JOIN imports AS i USING (import_id)
     WHERE p.person_id = ? AND p.outcome IN ('attended', 'unknown')";

const PASSES: &str = "SELECT e.entitlement_id, e.state, e.starts_on, e.expires_on, e.uses_granted,
       p.terms_json,
       (SELECT coalesce(sum(u.uses), 0) FROM entitlement_uses AS u
        WHERE u.entitlement_id = e.entitlement_id) AS used,
       CASE WHEN e.starts_on IS NULL THEN (
         SELECT min(s.local_on) FROM bookings AS b JOIN sessions AS s USING (session_id)
         WHERE b.booking_id IN (SELECT u.booking_id FROM entitlement_uses AS u
           WHERE u.entitlement_id = e.entitlement_id
           GROUP BY u.booking_id HAVING sum(u.uses) > 0)) END AS first_used
     FROM entitlements AS e JOIN products AS p USING (product_id)
     WHERE e.person_id = ? AND e.merchant_id = ? AND e.source <> 'membership'
       AND e.state IN ('active', 'paused', ?)
     ORDER BY e.entitlement_id";

/// A time someone came, or is to come.
struct Came {
    studio: Id<Studio>,
    starts_at: Timestamp,
    on_day: Date,
    /// Someone who booked and was not checked in counts as here, or they would be missed too early.
    /// Only for the first visit, which is thanked for, it must be sure.
    is_sure: bool,
}

/// A pass they can still come with.
struct Usable {
    pass: Id<Pass>,
    begins_on: Option<Date>,
    /// `None` while nobody can know it, as before its first visit and while it is frozen.
    ends_on: Option<Date>,
    visits_left: Option<u32>,
}

struct Who {
    home: Option<Id<Studio>>,
    said: ConsentState,
    is_paused: bool,
    /// Whoever the import brought over is no new client.
    was_brought_over: bool,
    memberships: i64,
    has_mailbox: bool,
}

fn who(row: &dyn Row) -> Result<Who, DbFault> {
    let said = row.maybe_text("said")?;
    let said = said.map(|_| chosen(row, "said")).transpose()?;
    let others = if row.int("refusals")? > 0 {
        ConsentState::Refused
    } else {
        ConsentState::Unknown
    };
    Ok(Who {
        home: maybe_parsed(row, "home_studio_id")?,
        said: said.unwrap_or(others),
        is_paused: row.int("pauses")? > 0,
        was_brought_over: row.int("brought_over")? > 0,
        memberships: row.int("memberships")?,
        has_mailbox: row.maybe_int("has_mailbox")? == Some(1),
    })
}

fn past_visit(row: &dyn Row) -> Result<Came, DbFault> {
    let on_day: Date = parsed(row, "on_day")?;
    let midnight = Offset::UTC.to_timestamp(on_day.at(0, 0, 0, 0));
    Ok(Came {
        studio: parsed(row, "studio_id")?,
        starts_at: midnight.map_err(|_| DbFault::Corrupt { column: "on_day" })?,
        on_day,
        is_sure: true,
    })
}

fn usable(row: &dyn Row) -> Result<Option<Usable>, DbFault> {
    let column = "uses_granted";
    let used = row.int("used")?;
    let left = row.maybe_int(column)?.map(|all| all.saturating_sub(used));
    if left.is_some_and(|left| left <= 0) {
        return Ok(None);
    }
    let begins_on = maybe_parsed(row, "starts_on")?;
    let first: Option<Date> = maybe_parsed(row, "first_used")?;
    let window = if let Some(from) = begins_on {
        let until = maybe_parsed(row, "expires_on")?;
        Window::Fixed { from, until }
    } else {
        let terms: ProductTerms = json(row, "terms_json")?;
        Window::FromFirstUse {
            lasts: lasts(&terms),
            used: first.map(|first| UsedDays { first, last: first }),
        }
    };
    let state: PassState = chosen(row, "state")?;
    Ok(Some(Usable {
        pass: parsed(row, "entitlement_id")?,
        begins_on: begins_on.or(first),
        ends_on: window.until().filter(|_| state != PassState::Paused),
        visits_left: left
            .map(u32::try_from)
            .transpose()
            .map_err(|_| DbFault::Corrupt { column })?,
    }))
}

/// The one that ends last, of those that are not over. `None` if nobody can know the end of one.
fn last_pass(all: Vec<Usable>, from: Date) -> Option<LastPass> {
    let mut last: Option<LastPass> = None;
    for one in all {
        let (begins_on, ends_on) = one.begins_on.zip(one.ends_on)?;
        let is_later = last.as_ref().is_none_or(|last| ends_on > last.ends_on);
        if ends_on >= from && is_later {
            last = Some(LastPass {
                pass: one.pass,
                begins_on,
                ends_on,
                visits_left: one.visits_left,
            });
        }
    }
    last
}

/// Their visits at all studios of the company, if they were last at one of `places`: only the entity
/// where someone was last writes about them.
fn visits(came: &[Came], places: &[Id<Studio>], is_new: bool, lately_from: Date) -> Option<Visits> {
    let last = came.iter().map(|visit| visit.starts_at).max()?;
    let mut latest = came.iter().filter(|visit| visit.starts_at == last);
    if !latest.any(|visit| places.contains(&visit.studio)) {
        return None;
    }
    let sure = came.iter().filter(|visit| visit.is_sure && is_new);
    let lately = came.iter().filter(|visit| visit.on_day >= lately_from);
    Some(Visits {
        first_on: sure.map(|visit| visit.on_day).min(),
        last_on: came.iter().map(|visit| visit.on_day).max()?,
        lately: u32::try_from(lately.count()).unwrap_or(u32::MAX),
    })
}

/// Which studio writes: where they were last, their own, or the first.
fn writes(came: &[Came], places: &[Id<Studio>], home: Option<Id<Studio>>) -> Option<Id<Studio>> {
    let here = came.iter().filter(|visit| places.contains(&visit.studio));
    let last = here.max_by_key(|visit| visit.starts_at);
    let last = last.map(|visit| visit.studio.clone());
    let home = || home.filter(|home| places.contains(home));
    last.or_else(home).or_else(|| places.iter().min().cloned())
}

/// A pass that is over is only looked at to see what would have gone out on earlier days.
fn or_expired(among: AmongClients<'_>) -> &'static str {
    let yesterday = days_from(Offset::UTC.to_datetime(among.now).date(), -1);
    if among.passes_from < yesterday {
        "expired"
    } else {
        "active"
    }
}

impl<S: Sql> SqlRepos<'_, S> {
    pub(super) fn clients_near(
        &self,
        among: AmongClients<'_>,
        near: Near,
        after: Option<&Id<Person>>,
        most: u32,
    ) -> Result<Vec<Id<Person>>, DbFault> {
        let (from, until) = match near {
            Near::First(from, until) | Near::Last(from, until) | Near::PassEnds(from, until) => {
                (from, until)
            }
            // A day more, because studios have different clocks.
            Near::Visits(_) => {
                let today = Offset::UTC.to_datetime(among.now).date();
                (among.lately_from, days_from(today, 1))
            }
        };
        let mut values = vec![
            day(from),
            day(until),
            after.map_or("", Id::as_str).into(),
            i64::from(most).into(),
        ];
        let sql = match near {
            Near::First(..) | Near::Last(..) => CAME_BETWEEN,
            Near::Visits(fewest) => {
                values.push(i64::from(fewest).into());
                CAME_OFTEN
            }
            Near::PassEnds(..) => {
                values.extend([among.merchant.as_str().into(), or_expired(among).into()]);
                PASS_MAY_END
            }
        };
        self.0.rows(sql, &values, |row| parsed(row, "person_id"))
    }

    pub(super) fn client_now(
        &self,
        among: AmongClients<'_>,
        person: &Id<Person>,
    ) -> Result<Option<NearClient>, DbFault> {
        let asked: [SqlValue; 2] = [person.as_str().into(), among.merchant.as_str().into()];
        let Some(who) = first(self.0.rows(WHO, &asked, who)?) else {
            return Ok(None);
        };
        let places = self.0.rows(
            "SELECT studio_id FROM studios WHERE merchant_id = ?",
            &[among.merchant.as_str().into()],
            |row| parsed(row, "studio_id"),
        )?;
        let (came, comes_again) = self.came(among.now, person)?;
        let pass = if who.memberships > 0 {
            None
        } else {
            let [person, merchant] = asked;
            let asked = [person, merchant, or_expired(among).into()];
            let all = self.0.rows(PASSES, &asked, usable)?;
            last_pass(all.into_iter().flatten().collect(), among.passes_from)
        };
        Ok(Some(NearClient {
            person: person.clone(),
            studio: writes(&came, &places, who.home),
            facts: ClientFacts {
                visits: visits(&came, &places, !who.was_brought_over, among.lately_from),
                comes_again,
                pass,
                said: who.said,
                no_we_miss_you: who.is_paused,
            },
            has_mailbox: who.has_mailbox,
        }))
    }

    /// When they came, and whether they are to come again.
    fn came(&self, now: Timestamp, person: &Id<Person>) -> Result<(Vec<Came>, bool), DbFault> {
        let asked = [person.as_str().into()];
        let booked = self.0.rows(BOOKINGS, &asked, |row| {
            let state = row.text("state")?;
            let is_over = after(time(row, "ends_at")?, SURE_AFTER) <= now;
            let came = Came {
                studio: parsed(row, "studio_id")?,
                starts_at: time(row, "starts_at")?,
                on_day: parsed(row, "local_on")?,
                is_sure: state == "attended" || is_over,
            };
            Ok((state, came))
        })?;
        let mut comes = booked.iter().filter(|(state, _)| state != "attended");
        let comes_again = comes.any(|(_, visit)| visit.starts_at > now);
        let has_place = |state: &str| matches!(state, "attended" | "booked");
        let booked = booked.into_iter().filter(|(state, _)| has_place(state));
        let mut came: Vec<_> = booked.map(|(_, visit)| visit).collect();
        came.extend(self.0.rows(PAST_VISITS, &asked, past_visit)?);
        came.retain(|visit| visit.starts_at <= now);
        Ok((came, comes_again))
    }
}
