//! Who fits a group. The database answers, and a plain rule in Rust says the same about people
//! made up at random.

use openmind_contract::typed::Within;
use std::num::{NonZeroU8, NonZeroU16};

use jiff::Span;
use jiff::civil::{Date, date};
use openmind_contract::campaigns::Holds;
use openmind_contract::tags::ArchiveTag;
use openmind_core::id::{Kind, Person, Tag};
use openmind_core::membership::MembershipState;
use openmind_core::pass::{PassState, UsedDays, Window, is_over};
use openmind_core::product::Lasts;
use openmind_ports::repos::campaigns::Moment;
use openmind_ports::repos::{Ending, Store as _};
use serde::Serialize;

use super::*;

mod client_facts;

/// How a pass that begins with its first visit came to run.
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
enum Runs {
    /// From December on, and to so many days from today. Below 0 it is over.
    Until(i64),
    Forever,
    /// From the visit at this place of the list. If there is none, it has not begun.
    FromVisit(usize),
}

/// A pass, of a product that is good for 30 days or for one month from its first visit.
#[derive(Clone, Debug, Serialize)]
struct Ticket {
    runs: Runs,
    product: u8,
    left: Option<i64>,
    state: PassState,
}

#[derive(Clone, Copy, Debug, Serialize)]
struct Visit {
    /// How many whole days ago, an hour more. Below 0 it is still to come.
    ago: i64,
    class: u8,
    /// The first two are places of the same merchant.
    place: u8,
    state: &'static str,
    is_called_off: bool,
}

/// Someone who may fit.
#[derive(Clone, Debug, Serialize)]
struct Someone {
    number: usize,
    home: Option<u8>,
    tags: Vec<u8>,
    member: Option<MembershipState>,
    /// Who pays for the membership.
    payer: usize,
    child: Option<usize>,
    visits: Vec<Visit>,
    /// Before the studio moved here: how many days ago, and what became of it.
    past: Vec<(i64, &'static str)>,
    tickets: Vec<Ticket>,
}

/// The same numbers each time.
struct Dice(u64);

impl Dice {
    fn below(&mut self, most: u64) -> u64 {
        let next = self.0.wrapping_mul(6_364_136_223_846_793_005);
        self.0 = next.wrapping_add(1_442_695_040_888_963_407);
        self.0.checked_shr(33).unwrap().checked_rem(most).unwrap()
    }

    fn day(&mut self, most: u64) -> i64 {
        i64::try_from(self.below(most)).unwrap()
    }

    fn one_in(&mut self, most: u64) -> bool {
        self.below(most) == 0
    }

    fn one_of<T: Copy>(&mut self, all: &[T]) -> T {
        let place = self.below(u64::try_from(all.len()).unwrap());
        all[usize::try_from(place).unwrap()]
    }

    fn maybe(&mut self, least: u16, most: u64) -> Option<u16> {
        let number = u16::try_from(self.below(most)).unwrap();
        self.one_in(4).then(|| least.max(number))
    }

    /// 1, 2, both or none.
    fn some_of<K: Kind>(&mut self, most: u64) -> Vec<Id<K>> {
        match self.below(most) {
            0 => vec![id(1)],
            1 => vec![id(2)],
            2 => vec![id(1), id(2)],
            _ => vec![],
        }
    }

    fn visit(&mut self) -> Visit {
        let states = ["booked", "attended", "no_show", "cancelled", "waitlisted"];
        let any = self.one_of(&states);
        Visit {
            ago: self.day(66).checked_sub(6).unwrap(),
            class: self.one_of(&[1, 2]),
            place: self.one_of(&[1, 1, 1, 2, 3]),
            state: self.one_of(&["booked", "attended", any]),
            is_called_off: self.one_in(12),
        }
    }

    fn ticket(&mut self) -> Ticket {
        let begun = usize::try_from(self.below(3)).unwrap();
        let until = self.day(50).checked_sub(10).unwrap();
        let states = [PassState::Paused, PassState::Expired, PassState::Void];
        let odd = self.one_of(&states);
        Ticket {
            runs: self.one_of(&[Runs::Until(until), Runs::Forever, Runs::FromVisit(begun)]),
            product: self.one_of(&[1, 2]),
            left: (!self.one_in(5)).then(|| self.day(4)),
            state: self.one_of(&[PassState::Active, PassState::Active, odd]),
        }
    }

    fn someone(&mut self, number: usize) -> Someone {
        let states = [
            MembershipState::Pending,
            MembershipState::Active,
            MembershipState::Frozen,
            MembershipState::PastDue,
            MembershipState::Ending,
            MembershipState::Ended,
        ];
        let member = self.one_of(&states);
        let other = number.saturating_sub(1);
        Someone {
            number,
            home: self.one_of(&[None, None, Some(1), Some(2), Some(3)]),
            tags: [1, 2].into_iter().filter(|_| self.one_in(3)).collect(),
            member: self.one_in(3).then_some(member),
            payer: self.one_of(&[number, other]),
            child: (number > 0 && self.one_in(8)).then_some(other),
            visits: (0..self.below(5)).map(|_| self.visit()).collect(),
            past: (0..self.below(3).saturating_sub(1))
                .map(|_| {
                    (
                        self.day(70),
                        self.one_of(&["attended", "unknown", "no_show"]),
                    )
                })
                .collect(),
            tickets: (0..self.below(3)).map(|_| self.ticket()).collect(),
        }
    }

    fn group(&mut self) -> Audience {
        let min_visits = self.maybe(1, 4);
        let holds = [Holds::Membership, Holds::Pass, Holds::Nothing];
        let kind = usize::try_from(self.below(12)).unwrap();
        Audience {
            of: self.one_of(&[AudienceOf::Company, AudienceOf::Studio]),
            tag_ids: self.some_of(16),
            without_tag_ids: self.some_of(16),
            service_ids: self.some_of(10),
            visited_within_days: self.maybe(1, 50).map(Into::into),
            away_for_days: self.maybe(1, 50).map(Into::into),
            min_visits: min_visits.map(Into::into),
            max_visits: self.maybe(min_visits.unwrap_or(0), 4).map(Into::into),
            first_visit_within_days: self.maybe(1, 60).map(Into::into),
            pass_ends_within_days: self.maybe(0, 40).map(Into::into),
            max_visits_left: self.maybe(1, 6).map(Into::into),
            holds: holds.get(kind).copied(),
        }
    }
}

const TODAY: Date = date(2027, 1, 5);

fn days_on(days: i64) -> Date {
    TODAY.checked_add(Span::new().days(days)).unwrap()
}

impl Visit {
    fn is_at(&self, of: AudienceOf) -> bool {
        self.place == 1 || (of == AudienceOf::Company && self.place == 2)
    }

    fn is_kept(&self) -> bool {
        matches!(self.state, "booked" | "attended")
    }

    /// They mean to come, or did.
    fn is_near(&self, days: i64) -> bool {
        self.ago < days && (self.is_kept() || (self.ago < 0 && self.state == "waitlisted"))
    }
}

impl Someone {
    fn visits_at(&self, of: AudienceOf) -> Vec<Visit> {
        let past = self
            .past
            .iter()
            .filter(|(_, outcome)| *outcome != "no_show");
        // They were all at the first studio, and in no class of ours.
        let past = past.map(|(ago, _)| Visit {
            ago: *ago,
            class: 9,
            place: 1,
            state: "attended",
            is_called_off: false,
        });
        let all = self.visits.iter().copied().chain(past);
        all.filter(|visit| visit.is_at(of) && !visit.is_called_off)
            .collect()
    }

    fn came(&self, of: AudienceOf) -> Vec<Visit> {
        let mut all = self.visits_at(of);
        all.retain(|visit| visit.is_kept() && visit.ago >= 0);
        all
    }

    fn is_theirs(&self, of: AudienceOf) -> bool {
        let is_home = self.home == Some(1) || (of == AudienceOf::Company && self.home == Some(2));
        is_home || !self.visits_at(of).is_empty()
    }

    fn fits_visits(&self, audience: &Audience) -> bool {
        let within = audience.visited_within_days.map(|n| i64::from(n.get()));
        let classes = &audience.service_ids;
        let mut counted = self.came(audience.of);
        counted.retain(|visit| within.is_none_or(|within| visit.ago < within));
        counted.retain(|visit| classes.is_empty() || classes.contains(&id(visit.class)));
        let counted = u16::try_from(counted.len()).unwrap();
        let most = audience.max_visits.map(Within::get);
        match (audience.min_visits.map(Within::get), most) {
            (Some(least), most) => (least..=most.unwrap_or(u16::MAX)).contains(&counted),
            (None, Some(0)) => counted == 0,
            (None, most) => {
                let must_come = within.is_some() || !classes.is_empty();
                (u16::from(must_come)..=most.unwrap_or(u16::MAX)).contains(&counted)
            }
        }
    }

    fn fits_times(&self, audience: &Audience) -> bool {
        let first = self.came(audience.of).iter().map(|visit| visit.ago).max();
        let is_new = |days: u16| first.is_some_and(|first| first < i64::from(days));
        let is_away = |days: u16| {
            let all = self.visits_at(audience.of);
            first.is_some() && !all.iter().any(|visit| visit.is_near(i64::from(days)))
        };
        audience
            .first_visit_within_days
            .map(Within::get)
            .is_none_or(is_new)
            && audience.away_for_days.map(Within::get).is_none_or(is_away)
    }

    /// As booking sees it.
    fn window(&self, ticket: &Ticket) -> Window {
        let fixed = |until| Window::Fixed {
            from: date(2026, 12, 1),
            until,
        };
        match ticket.runs {
            Runs::Until(days) => fixed(Some(days_on(days))),
            Runs::Forever => fixed(None),
            Runs::FromVisit(place) => Window::FromFirstUse {
                lasts: match ticket.product {
                    1 => Lasts::Days(NonZeroU16::new(30).unwrap()),
                    _ => Lasts::Months(NonZeroU8::MIN),
                },
                used: self.visits.get(place).map(|visit| {
                    let day = days_on(visit.ago.checked_neg().unwrap());
                    UsedDays {
                        first: day,
                        last: day,
                    }
                }),
            },
        }
    }

    /// The last day of each pass that can be used now or later, and the visits left on it.
    fn usable(&self) -> Vec<(Option<Date>, Option<i64>)> {
        let mut all = Vec::new();
        for ticket in &self.tickets {
            let window = self.window(ticket);
            let end = match ticket.state {
                PassState::Active if !is_over(window, TODAY) => window.until(),
                PassState::Paused => None,
                PassState::Active | PassState::Expired | PassState::Void => continue,
            };
            all.push((end, ticket.left));
        }
        all.retain(|(_, left)| left.is_none_or(|left| left > 0));
        all
    }

    fn is_member(&self) -> bool {
        self.member.is_some_and(|state| {
            !matches!(state, MembershipState::Pending | MembershipState::Ended)
        })
    }

    fn holds(&self, all: &[Self]) -> Option<Holds> {
        if self.is_member() {
            return Some(Holds::Membership);
        }
        if !self.usable().is_empty() {
            return Some(Holds::Pass);
        }
        let pays = all.iter().any(|one| {
            one.payer == self.number && one.member.is_some_and(|one| one != MembershipState::Ended)
        });
        let waits = self.member == Some(MembershipState::Pending);
        let child = self.child.map(|child| &all[child]);
        let brings = child.is_some_and(|child| child.is_member() || !child.usable().is_empty());
        (!pays && !waits && !brings).then_some(Holds::Nothing)
    }

    fn fits_passes(&self, audience: &Audience) -> bool {
        let usable = self.usable();
        let has_pass = !self.is_member() && !usable.is_empty();
        let ends = |days: u16| {
            let last = days_on(i64::from(days));
            usable
                .iter()
                .all(|(end, _)| end.is_some_and(|end| end <= last))
        };
        let runs_out = |most: u16| {
            let left: Option<i64> = usable.iter().map(|(_, left)| *left).sum();
            left.is_some_and(|left| left <= i64::from(most))
        };
        let ends_then = audience.pass_ends_within_days;
        let left = audience.max_visits_left;
        ends_then.is_none_or(|days| has_pass && ends(days.get()))
            && left.is_none_or(|most| has_pass && runs_out(most.get()))
    }

    fn fits_tags(&self, audience: &Audience) -> bool {
        let has_one = |asked: &[Id<Tag>]| self.tags.iter().any(|tag| asked.contains(&id(*tag)));
        (audience.tag_ids.is_empty() || has_one(&audience.tag_ids))
            && !has_one(&audience.without_tag_ids)
    }

    fn fits(&self, audience: &Audience, all: &[Self]) -> bool {
        let holds = audience.holds;
        self.is_theirs(audience.of)
            && self.fits_tags(audience)
            && self.fits_visits(audience)
            && self.fits_times(audience)
            && self.fits_passes(audience)
            && holds.is_none_or(|holds| Some(holds) == self.holds(all))
    }
}

/// All have an address and agreed.
const PEOPLE: [&str; 3] = [
    r"INSERT INTO people (person_id, given_name, family_name, home_studio_id, state, created_at, updated_at)
  SELECT printf('per_1%025d', value ->> 'number'), 'P', 'Q', CASE WHEN value ->> 'home' IS NOT NULL
    THEN 'stu_' || printf('%010d', value ->> 'home') || '0000000000000000' END, 'active', 0, 0
  FROM json_each(?1)",
    r"INSERT INTO contact_points (contact_point_id, person_id, kind, value)
  SELECT printf('cnt_1%025d', value ->> 'number'), printf('per_1%025d', value ->> 'number'), 'email',
    (value ->> 'number') || '@example.com' FROM json_each(?1)",
    r"INSERT INTO consents SELECT printf('per_1%025d', value ->> 'number'), 'email', 'marketing', 'granted', 'settings', 0
  FROM json_each(?1)",
];
const TAGGED: &str = r"INSERT INTO person_tags
  SELECT printf('per_1%025d', p.value ->> 'number'), 'tag_' || printf('%010d', t.value) || '0000000000000000', 'staff', NULL, 0
  FROM json_each(?1) AS p, json_each(p.value -> 'tags') AS t";
const CHILDREN: &str = r"INSERT INTO guardianships (guardian_id, dependent_id, can_book, can_pay)
  SELECT printf('per_1%025d', value ->> 'number'), printf('per_1%025d', value ->> 'child'), 1, 1
  FROM json_each(?1) WHERE value ->> 'child' IS NOT NULL";
const MEMBERS: &str = r"INSERT INTO memberships (membership_id, person_id, payer_id, product_id, merchant_id, studio_id,
    state, terms_json, anchor_day, started_on, next_bill_on, created_at, version)
  SELECT printf('mem_1%025d', value ->> 'number'), printf('per_1%025d', value ->> 'number'),
    printf('per_1%025d', value ->> 'payer'), 'prd_00000000010000000000000000',
    'mer_00000000010000000000000000', 'stu_00000000010000000000000000', value ->> 'member', '{}', 1,
    '2026-12-01', '2027-02-01', 0, 1
  FROM json_each(?1) WHERE value ->> 'member' IS NOT NULL";
const SESSIONS: &str = r"INSERT INTO sessions (session_id, studio_id, service_id, starts_at, ends_at, local_on, local_time,
    capacity, state, place, version)
  SELECT printf('ses_1%05d%020d', p.key, v.key), 'stu_' || printf('%010d', v.value ->> 'place') || '0000000000000000',
    'svc_' || printf('%010d', v.value ->> 'class') || '0000000000000000',
    unixepoch('2027-01-05T13:00:00Z') * 1000 - (v.value ->> 'ago') * 86400000,
    unixepoch('2027-01-05T14:00:00Z') * 1000 - (v.value ->> 'ago') * 86400000,
    date('2027-01-05', (0 - (v.value ->> 'ago')) || ' days'), '08:00', 10,
    CASE v.value ->> 'is_called_off' WHEN 1 THEN 'cancelled' ELSE 'open' END, 'studio', 1
  FROM json_each(?1) AS p, json_each(p.value -> 'visits') AS v";
const BOOKINGS: &str = r"INSERT INTO bookings (booking_id, session_id, person_id, attendance_mode, state, source,
    waitlist_order, created_at, version)
  SELECT printf('bkg_1%05d%020d', p.key, v.key), printf('ses_1%05d%020d', p.key, v.key),
    printf('per_1%025d', p.value ->> 'number'), 'in_person', v.value ->> 'state', 'client', 1, 0, 1
  FROM json_each(?1) AS p, json_each(p.value -> 'visits') AS v";
const PAST: &str = r"INSERT INTO past_visits (import_id, outside_id, person_id, service_name, on_day, outcome)
  SELECT 'imp_00000000010000000000000000', p.key || '/' || v.key, printf('per_1%025d', p.value ->> 'number'), 'Flow',
    date('2027-01-05', (0 - (v.value ->> 0)) || ' days'), v.value ->> 1
  FROM json_each(?1) AS p, json_each(p.value -> 'past') AS v";
/// Each began with ten visits more than are left.
const TICKETS: &str = r"INSERT INTO entitlements
  SELECT printf('pas_1%05d%020d', p.key, t.key), printf('per_1%025d', p.value ->> 'number'),
    'prd_' || printf('%010d', t.value ->> 'product') || '0000000000000000', 'mer_00000000010000000000000000',
    'courtesy', NULL, (t.value ->> 'left') + 10, 0,
    CASE WHEN t.value ->> '$.runs.from_visit' IS NULL THEN '2026-12-01' END,
    date('2027-01-05', (t.value ->> '$.runs.until') || ' days'), t.value ->> 'state', 0
  FROM json_each(?1) AS p, json_each(p.value -> 'tickets') AS t";
/// One for the first visit, if there was one, and one more that was given back.
const USED: [&str; 3] = [
    r"INSERT INTO entitlement_uses (use_id, entitlement_id, booking_id, uses, reason, value_cents, at)
  SELECT printf('use_1%05d%020d', p.key, t.key), printf('pas_1%05d%020d', p.key, t.key),
    printf('bkg_1%05d%020d', p.key, t.value ->> '$.runs.from_visit'), 1, 'booking', 0, 0
  FROM json_each(?1) AS p, json_each(p.value -> 'tickets') AS t
  WHERE t.value ->> '$.runs.from_visit' < json_array_length(p.value -> 'visits')",
    r"INSERT INTO entitlement_uses (use_id, entitlement_id, booking_id, uses, reason, value_cents, at)
  SELECT printf('use_%d%05d%020d', 3 + n.value, p.key, t.key), printf('pas_1%05d%020d', p.key, t.key),
    printf('bkg_1%05d%020d', p.key, v.key), n.value, 'booking', 0, 0
  FROM json_each(?1) AS p, json_each(p.value -> 'tickets') AS t, json_each(p.value -> 'visits') AS v,
    json_each('[1, -1]') AS n
  WHERE v.key = 3",
    r"INSERT INTO entitlement_uses (use_id, entitlement_id, uses, reason, value_cents, at)
  SELECT 'use_7' || substr(entitlement_id, 6), entitlement_id,
    10 - (SELECT coalesce(sum(u.uses), 0) FROM entitlement_uses AS u WHERE u.entitlement_id = e.entitlement_id),
    'adjustment', 0, 0
  FROM entitlements AS e WHERE uses_granted IS NOT NULL AND ?1 <> ''",
];

/// Two studios of one merchant, and one of another.
fn town(people: &[Someone]) -> Office {
    let office = hub();
    office.studio.script(
        r#"INSERT INTO merchants VALUES ('mer_00000000020000000000000000', 'Bay', 'USD', 'America/New_York', 'none', 'live', 1, 1);
         INSERT INTO studios VALUES
           ('stu_00000000020000000000000000', 'both', 'mer_00000000010000000000000000', 'y', 'Y', 'America/New_York', 'en', '{}', 'open', 0, 1),
           ('stu_00000000030000000000000000', 'both', 'mer_00000000020000000000000000', 'z', 'Z', 'America/New_York', 'en', '{}', 'open', 0, 1);
         INSERT INTO imports (import_id, merchant_id, studio_id, source, future_uses, state, round, started_by, started_at)
         VALUES ('imp_00000000010000000000000000', 'mer_00000000010000000000000000', 'stu_00000000010000000000000000',
           'csv', 'not_yet', 'moved', 1, 'per_00000000010000000000000000', 0);
         INSERT INTO tags VALUES ('tag_00000000010000000000000000', 'Regulars', '#336699', 'person', NULL, NULL),
           ('tag_00000000020000000000000000', 'Early birds', '#336699', 'person', NULL, NULL);
         INSERT INTO services VALUES
           ('svc_00000000010000000000000000', 'class', 'flow', '{}', 60, 10, 'in_person', NULL, NULL, 1),
           ('svc_00000000020000000000000000', 'class', 'rest', '{}', 60, 10, 'in_person', NULL, NULL, 1);
         INSERT INTO products VALUES
           ('prd_00000000010000000000000000', 'mer_00000000010000000000000000', 'pack', '{}',
             '{"type":"pack","uses":10,"valid":{"starts":"first_use","lasts":{"type":"days","count":30}}}', 'none', NULL, NULL, 1, 1, NULL),
           ('prd_00000000020000000000000000', 'mer_00000000010000000000000000', 'pack', '{}',
             '{"type":"pack","uses":10,"valid":{"starts":"first_use","lasts":{"type":"months","count":1}}}', 'none', NULL, NULL, 1, 1, NULL);"#,
    );
    let people = serde_json::to_string(people).unwrap();
    let rest = [TAGGED, CHILDREN, MEMBERS, SESSIONS, BOOKINGS, PAST, TICKETS];
    for sql in PEOPLE.into_iter().chain(rest).chain(USED) {
        let run = |tx: &_| Sql::run(tx, sql, &[people.as_str().into()]);
        office.studio.store.0.transact(run).unwrap();
    }
    office
}

impl Office {
    /// Whom the email goes to, if it went out now, and how many the screen says.
    fn fit(&self, audience: Audience) -> (Vec<Id<Person>>, u32) {
        let campaign = self.writes_to(audience);
        let counts = self.group_counts(&campaign);
        let moment = Moment {
            now: self.now,
            today: TODAY,
        };
        let lined_up = self.studio.store.change(&mut |repos| {
            let row = repos.campaigns().get(&campaign)?.unwrap();
            repos.campaigns().open_line(&row.id)?;
            while repos.campaigns().line_up(&row, moment, 40)? {}
            Ok(Ending::Keep)
        });
        assert!(lined_up.is_ok());
        let line = "SELECT person_id FROM campaign_people WHERE campaign_id = ? ORDER BY person_id";
        let found: Result<Vec<String>, DbFault> = self.studio.store.0.look(|tx| {
            tx.rows(line, &[campaign.as_str().into()], |row| {
                row.text("person_id")
            })
        });
        let ids = found.unwrap().into_iter().map(|id| id.parse().unwrap());
        (ids.collect(), counts.emails)
    }
}

#[test]
fn the_database_and_the_plain_rule_agree_on_who_fits() {
    let mut dice = Dice(7);
    let people: Vec<_> = (0..150).map(|number| dice.someone(number)).collect();
    let office = town(&people);
    let (mut some, mut none) = (0_u32, 0_u32);
    for _ in 0..400 {
        let group = dice.group();
        let fit = people.iter().filter(|one| one.fits(&group, &people));
        let wanted: Vec<Id<Person>> = fit
            .map(|one| format!("per_1{:025}", one.number).parse().unwrap())
            .collect();
        let (found, count) = office.fit(group.clone());
        assert_eq!(found, wanted, "{group:?}");
        assert_eq!(usize::try_from(count).unwrap(), wanted.len(), "{group:?}");
        let sort = if wanted.is_empty() {
            &mut none
        } else {
            &mut some
        };
        *sort = sort.saturating_add(1);
    }
    // Groups with nobody in them prove little.
    assert!(some > 200, "{some} with people, {none} without");
}

#[test]
fn a_month_from_january_31_ends_with_february() {
    let client = Someone {
        number: 0,
        home: None,
        tags: vec![],
        member: None,
        payer: 0,
        child: None,
        visits: vec![Visit {
            ago: -26,
            class: 1,
            place: 1,
            state: "booked",
            is_called_off: false,
        }],
        past: vec![],
        tickets: vec![Ticket {
            runs: Runs::FromVisit(0),
            product: 2,
            left: Some(3),
            state: PassState::Active,
        }],
    };
    let office = town(&[client]);
    let within = |days| Audience {
        pass_ends_within_days: Some(days),
        ..Audience::default()
    };
    assert_eq!(office.fit(within(53.into())).1, 0);
    assert_eq!(office.fit(within(54.into())).1, 1);
}

#[test]
fn a_tag_that_was_removed_widens_no_group_and_can_be_taken_out() {
    let mut dice = Dice(7);
    let people: Vec<_> = (0..30).map(|number| dice.someone(number)).collect();
    let office = town(&people);
    let without = Audience {
        of: AudienceOf::Company,
        without_tag_ids: vec![id(1)],
        service_ids: vec![id(1)],
        ..Audience::default()
    };
    assert!(office.fit(without.clone()).1 > 0);
    let changed = |audience: &Audience| {
        let now = office.campaign();
        let change = ChangeCampaign {
            campaign_id: now.campaign_id,
            audience: audience.clone(),
            version: now.version,
            ..ChangeCampaign::example()
        };
        office.act(BO, &change)
    };
    let removed = ArchiveTag { tag_id: id(1) };
    assert!(office.act(ANA, &removed).is_ok());
    office.studio.script("UPDATE services SET archived_at = 1");
    // It can still be changed as it is, and then nobody gets it.
    assert!(changed(&without).is_ok());
    let create = CreateCampaign {
        audience: without.clone(),
        ..CreateCampaign::example()
    };
    let fields = wrong(office.act(BO, &create)).into_iter();
    let fields: Vec<_> = fields.map(|(field, _)| field).collect();
    assert_eq!(fields, ["audience.without_tag_ids", "audience.service_ids"]);
    let nobody = office.group_counts(&office.campaign().campaign_id);
    assert_eq!(nobody.people, 0);
    let freed = Audience {
        without_tag_ids: vec![],
        ..without
    };
    assert!(changed(&freed).is_ok());
    assert!(office.group_counts(&office.campaign().campaign_id).people > 0);
}

#[test]
fn a_group_that_nobody_can_be_in_is_refused() {
    let office = town(&[]);
    let fields = |audience| -> Vec<String> {
        let create = CreateCampaign {
            audience,
            ..CreateCampaign::example()
        };
        let fields = wrong(office.act(BO, &create)).into_iter();
        fields.map(|(field, _)| field).collect()
    };
    let odd = Audience {
        first_visit_within_days: Some(0.into()),
        max_visits_left: Some(0.into()),
        pass_ends_within_days: Some(4_000.into()),
        ..Audience::default()
    };
    assert_eq!(
        fields(odd),
        [
            "audience.first_visit_within_days",
            "audience.pass_ends_within_days",
            "audience.max_visits_left",
        ]
    );
    let empty = Audience {
        min_visits: Some(5.into()),
        max_visits: Some(2.into()),
        service_ids: vec![id(9)],
        without_tag_ids: vec![id(9)],
        ..Audience::default()
    };
    assert_eq!(
        fields(empty),
        [
            "audience.max_visits",
            "audience.without_tag_ids",
            "audience.service_ids",
        ]
    );
}

#[test]
fn an_email_from_before_these_questions_keeps_its_group() {
    let old = r#"{"of":"studio","tag_ids":[],"visited_within_days":30,"away_for_days":null}"#;
    let wanted = Audience {
        visited_within_days: Some(30.into()),
        ..Audience::default()
    };
    assert_eq!(serde_json::from_str::<Audience>(old).unwrap(), wanted);
}
