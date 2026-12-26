//! Who fits a group. The database answers, and a plain rule in Rust says the same about people
//! made up at random.

use openmind_contract::campaigns::Holds;
use openmind_core::id::Service;
use serde::Serialize;

use super::*;

/// A pass that is active or paused.
#[derive(Clone, Debug, Serialize)]
struct Ticket {
    /// In days from today. Below 0 it is over.
    ends_in: Option<i64>,
    left: Option<i64>,
    is_paused: bool,
}

/// Someone who may fit.
#[derive(Clone, Debug, Default, Serialize)]
struct Someone {
    number: usize,
    has_tag: bool,
    is_member: bool,
    /// How many whole days ago, an hour more, and to which class. Below 0 it is still to come.
    visits: Vec<(i64, u8)>,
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

    fn maybe(&mut self, least: u16, most: u64) -> Option<u16> {
        let number = u16::try_from(self.below(most)).unwrap();
        self.one_in(4).then(|| least.max(number))
    }

    fn someone(&mut self, number: usize) -> Someone {
        let mut visits: Vec<_> = (0..self.below(5))
            .map(|_| (self.day(60), u8::from(self.one_in(2))))
            .collect();
        if self.one_in(6) {
            visits.push((-5, 0));
        }
        visits.sort_unstable();
        visits.dedup();
        let tickets = (0..self.below(3)).map(|_| Ticket {
            ends_in: (!self.one_in(4)).then(|| self.day(50).checked_sub(10).unwrap()),
            left: (!self.one_in(5)).then(|| self.day(4)),
            is_paused: self.one_in(6),
        });
        Someone {
            number,
            tickets: tickets.collect(),
            has_tag: self.one_in(2),
            is_member: self.one_in(5),
            visits,
        }
    }

    fn group(&mut self) -> Audience {
        let min_visits = self.maybe(1, 4);
        let tag = |is_asked: bool| is_asked.then(|| id(1)).into_iter().collect();
        let holds = [Holds::Membership, Holds::Pass, Holds::Nothing];
        let kind = usize::try_from(self.below(12)).unwrap();
        Audience {
            of: AudienceOf::Company,
            tag_ids: tag(self.one_in(6)),
            without_tag_ids: tag(self.one_in(6)),
            service_ids: tag_of_class(self.below(8)),
            visited_within_days: self.maybe(1, 50),
            away_for_days: self.maybe(1, 50),
            min_visits,
            max_visits: self.maybe(min_visits.unwrap_or(0), 5),
            first_visit_within_days: self.maybe(1, 60),
            pass_ends_within_days: self.maybe(0, 40),
            max_visits_left: self.maybe(1, 6),
            holds: holds.get(kind).copied(),
        }
    }
}

/// The first two numbers are classes.
fn tag_of_class(number: u64) -> Vec<Id<Service>> {
    match number {
        0 => vec![id(1)],
        1 => vec![id(2)],
        2 => vec![id(1), id(2)],
        _ => vec![],
    }
}

fn asks_for(audience: &Audience, class: u8) -> bool {
    let class = id(class.checked_add(1).unwrap());
    audience.service_ids.is_empty() || audience.service_ids.contains(&class)
}

impl Someone {
    /// Days ago, of what is over.
    fn came(&self) -> impl Iterator<Item = (i64, u8)> {
        self.visits.iter().copied().filter(|(ago, _)| *ago >= 0)
    }

    fn fits_visits(&self, audience: &Audience) -> bool {
        let within = audience.visited_within_days.map(i64::from);
        let counted = self.came().filter(|(ago, class)| {
            within.is_none_or(|within| *ago < within) && asks_for(audience, *class)
        });
        let counted = u16::try_from(counted.count()).unwrap();
        let must_come = within.is_some() || !audience.service_ids.is_empty();
        let fewest = audience.min_visits.unwrap_or(u16::from(must_come));
        counted >= fewest && audience.max_visits.is_none_or(|most| counted <= most)
    }

    fn fits_times(&self, audience: &Audience) -> bool {
        let first = self.came().map(|(ago, _)| ago).max();
        let is_new = |days: u16| first.is_some_and(|first| first < i64::from(days));
        let is_away = |days: u16| {
            let mut all = self.visits.iter();
            first.is_some() && all.all(|(ago, _)| *ago >= i64::from(days))
        };
        audience.first_visit_within_days.is_none_or(is_new)
            && audience.away_for_days.is_none_or(is_away)
    }

    fn usable(&self) -> Vec<&Ticket> {
        let usable = self.tickets.iter().filter(|one| {
            one.ends_in.is_none_or(|days| days >= 0) && one.left.is_none_or(|left| left > 0)
        });
        usable.collect()
    }

    fn holds(&self) -> Holds {
        if self.is_member {
            Holds::Membership
        } else if self.usable().is_empty() {
            Holds::Nothing
        } else {
            Holds::Pass
        }
    }

    fn fits_passes(&self, audience: &Audience) -> bool {
        let usable = self.usable();
        let has_pass = self.holds() == Holds::Pass;
        let ends = |days: u16| {
            let mut all = usable.iter();
            all.all(|one| !one.is_paused && one.ends_in.is_some_and(|end| end <= i64::from(days)))
        };
        let runs_out = |most: u16| {
            let left: Option<i64> = usable.iter().map(|one| one.left).sum();
            left.is_some_and(|left| left <= i64::from(most))
        };
        let ends_then = audience.pass_ends_within_days;
        let left = audience.max_visits_left;
        ends_then.is_none_or(|days| has_pass && ends(days))
            && left.is_none_or(|most| has_pass && runs_out(most))
            && audience.holds.is_none_or(|holds| holds == self.holds())
    }

    fn fits(&self, audience: &Audience) -> bool {
        (audience.tag_ids.is_empty() || self.has_tag)
            && (audience.without_tag_ids.is_empty() || !self.has_tag)
            && self.fits_visits(audience)
            && self.fits_times(audience)
            && self.fits_passes(audience)
    }
}

const PEOPLE: &str = r"INSERT INTO people (person_id, given_name, family_name, state, created_at, updated_at)
  SELECT printf('per_1%025d', value ->> 'number'), 'P', 'Q', 'active', 0, 0 FROM json_each(?1)";
const TAGGED: &str = r"INSERT INTO person_tags
  SELECT printf('per_1%025d', value ->> 'number'), 'tag_00000000010000000000000000', 'staff', NULL, 0
  FROM json_each(?1) WHERE value ->> 'has_tag'";
const MEMBERS: &str = r"INSERT INTO memberships (membership_id, person_id, payer_id, product_id, merchant_id, studio_id,
    state, terms_json, anchor_day, started_on, next_bill_on, created_at, version)
  SELECT printf('mem_1%025d', value ->> 'number'), printf('per_1%025d', value ->> 'number'),
    printf('per_1%025d', value ->> 'number'), 'prd_00000000010000000000000000',
    'mer_00000000010000000000000000', 'stu_00000000010000000000000000', 'past_due', '{}', 1,
    '2026-12-01', '2027-02-01', 0, 1
  FROM json_each(?1) WHERE value ->> 'is_member'";
const SESSIONS: &str = r"INSERT INTO sessions (session_id, studio_id, service_id, starts_at, ends_at, local_on, local_time,
    capacity, state, place, version)
  SELECT printf('ses_1%05d%020d', p.key, v.key), 'stu_00000000010000000000000000',
    CASE v.value ->> 1 WHEN 0 THEN 'svc_00000000010000000000000000' ELSE 'svc_00000000020000000000000000' END,
    unixepoch('2027-01-05T13:00:00Z') * 1000 - (v.value ->> 0) * 86400000,
    unixepoch('2027-01-05T14:00:00Z') * 1000 - (v.value ->> 0) * 86400000,
    '2027-01-01', '10:00', 10, 'open', 'studio', 1
  FROM json_each(?1) AS p, json_each(p.value -> 'visits') AS v";
const BOOKINGS: &str = r"INSERT INTO bookings (booking_id, session_id, person_id, attendance_mode, state, source, created_at, version)
  SELECT printf('bkg_1%05d%020d', p.key, v.key), printf('ses_1%05d%020d', p.key, v.key),
    printf('per_1%025d', p.value ->> 'number'), 'in_person', 'booked', 'client', 0, 1
  FROM json_each(?1) AS p, json_each(p.value -> 'visits') AS v";
/// Each began with ten visits more than are left.
const TICKETS: &str = r"INSERT INTO entitlements
  SELECT printf('pas_1%05d%020d', p.key, t.key), printf('per_1%025d', p.value ->> 'number'),
    'prd_00000000010000000000000000', 'mer_00000000010000000000000000', 'courtesy', NULL,
    (t.value ->> 'left') + 10, 0, '2026-12-01', date('2027-01-05', (t.value ->> 'ends_in') || ' days'),
    CASE t.value ->> 'is_paused' WHEN 1 THEN 'paused' ELSE 'active' END, 0
  FROM json_each(?1) AS p, json_each(p.value -> 'tickets') AS t";
const USED: &str = r"INSERT INTO entitlement_uses (use_id, entitlement_id, uses, reason, value_cents, at)
  SELECT 'use_' || substr(entitlement_id, 5), entitlement_id, 10, 'adjustment', 0, 0
  FROM entitlements WHERE uses_granted IS NOT NULL AND ?1 <> ''";

fn town(people: &[Someone]) -> Office {
    let office = hub();
    office.studio.script(
        r"INSERT INTO tags VALUES ('tag_00000000010000000000000000', 'Regulars', '#336699', 'person', NULL, NULL);
         INSERT INTO services VALUES
           ('svc_00000000010000000000000000', 'class', 'flow', '{}', 60, 10, 'in_person', NULL, NULL, 1),
           ('svc_00000000020000000000000000', 'class', 'rest', '{}', 60, 10, 'in_person', NULL, NULL, 1);
         INSERT INTO products VALUES ('prd_00000000010000000000000000', 'mer_00000000010000000000000000', 'pack',
           '{}', '{}', 'none', NULL, NULL, 1, 1, NULL);",
    );
    let people = serde_json::to_string(people).unwrap();
    for sql in [PEOPLE, TAGGED, MEMBERS, SESSIONS, BOOKINGS, TICKETS, USED] {
        let run = |tx: &_| Sql::run(tx, sql, &[people.as_str().into()]);
        office.studio.store.0.transact(run).unwrap();
    }
    office
}

impl Office {
    fn fit(&self, audience: Audience) -> usize {
        let input = format!("campaign_id={}", self.writes_to(audience));
        let sent = Sent {
            input: Input::Pairs(&input),
            idempotency_key: None,
        };
        let counts = read::<AudienceCounts>(self.ask::<CountAudience>(BO, sent));
        usize::try_from(counts.people).unwrap()
    }
}

#[test]
fn the_database_and_the_plain_rule_agree_on_who_fits() {
    let mut dice = Dice(7);
    let mut people: Vec<_> = (0..120).map(|number| dice.someone(number)).collect();
    let office = town(&people);
    // The team never came.
    people.extend([Someone::default(), Someone::default(), Someone::default()]);
    let (mut some, mut none) = (0_u32, 0_u32);
    for _ in 0..400 {
        let group = dice.group();
        let wanted = people.iter().filter(|one| one.fits(&group)).count();
        assert_eq!(office.fit(group.clone()), wanted, "{group:?}");
        let sort = if wanted == 0 { &mut none } else { &mut some };
        *sort = sort.saturating_add(1);
    }
    // Groups with nobody in them prove little.
    assert!(some > 200, "{some} with people, {none} without");
}

#[test]
fn a_group_that_nobody_can_be_in_is_refused() {
    let office = town(&[]);
    let odd = Audience {
        min_visits: Some(5),
        max_visits: Some(2),
        first_visit_within_days: Some(0),
        max_visits_left: Some(0),
        pass_ends_within_days: Some(4_000),
        service_ids: vec![id(9)],
        without_tag_ids: vec![id(9)],
        ..Audience::default()
    };
    let create = CreateCampaign {
        audience: odd,
        ..CreateCampaign::example()
    };
    let fields = wrong(office.act(BO, &create)).into_iter();
    assert_eq!(
        fields.map(|(field, _)| field).collect::<Vec<_>>(),
        [
            "audience.first_visit_within_days",
            "audience.pass_ends_within_days",
            "audience.max_visits_left",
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
        visited_within_days: Some(30),
        ..Audience::default()
    };
    assert_eq!(serde_json::from_str::<Audience>(old).unwrap(), wanted);
}
