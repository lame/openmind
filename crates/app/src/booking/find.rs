//! Whoever stands at the desk now, with all that is asked about them first: what they can use, what
//! they have booked, and what they still have to sign.

use jiff::{SignedDuration, Timestamp};
use openmind_contract::bookings::{AtDesk, BookingAtDesk, FindAtDesk, PassInfo, PersonAtDesk};
use openmind_contract::people::PersonLine;
use openmind_core::access::{ApiScope, Need, Permission, Scope};
use openmind_core::booking::check_in_open;
use openmind_core::id::{Id, Person, Studio};
use openmind_core::pass::PassState;
use openmind_ports::repos::Repos;
use openmind_ports::repos::bookings::VisitRow;

use super::is_over;
use super::lists::{Known, MOST_COMING, known, visit};
use crate::action::{Ask, CalledFrom, Facts, Query, Refusal, Stop};
use crate::forms::scans::unscanned;
use crate::forms::signing::missing;
use crate::passes::held_by;
use crate::people::{found, one};
use crate::plan::setting;

/// More than that, and another letter finds the person sooner than reading does.
const MOST_FOUND: u32 = 6;
const AHEAD: SignedDuration = SignedDuration::from_hours(7 * 24);

fn is_usable(pass: &PassInfo) -> bool {
    pass.state == PassState::Active && pass.left != Some(0)
}

fn people(asked: &FindAtDesk, repos: &dyn Repos) -> Result<Vec<PersonLine>, Stop> {
    match (&asked.search, &asked.person_id) {
        (Some(typed), None) => Ok(found(typed, MOST_FOUND, repos)?.items),
        (None, Some(person)) => Ok(vec![one(person, repos)?]),
        (Some(_), Some(_)) | (None, None) => Err(Refusal::wrong("search").into()),
    }
}

/// The desk of one studio, with what is the same for everyone who is found.
struct Desk<'a> {
    studio: &'a Id<Studio>,
    known: Known,
    /// What is over today stays: people pay after their class, and staff set right who came.
    since: Timestamp,
    repos: &'a dyn Repos,
    ask: &'a Ask<'a>,
}

impl Desk<'_> {
    fn bookings(&self, person: &Id<Person>) -> Result<Vec<BookingAtDesk>, Stop> {
        let now = self.ask.now;
        let until = now.checked_add(AHEAD).unwrap_or(Timestamp::MAX);
        let is_near = |row: &VisitRow| {
            row.session.studio == *self.studio
                && row.session.slot.starts_at < until
                && !is_over(&row.booking, now)
        };
        let rows = self
            .repos
            .bookings()
            .coming(person, self.since, MOST_COMING)?;
        let told = rows.into_iter().filter(is_near).filter_map(|row| {
            let open = check_in_open(row.session.state, row.session.slot.starts_at, now);
            let visit = visit(row, &self.known, self.repos, self.ask).transpose()?;
            Some(visit.map(|visit| BookingAtDesk {
                visit,
                check_in_open: open,
            }))
        });
        told.collect()
    }

    fn told(&self, person: PersonLine) -> Result<PersonAtDesk, Stop> {
        let mut passes = held_by(&person.person_id, self.repos, self.ask)?.items;
        passes.retain(is_usable);
        Ok(PersonAtDesk {
            passes,
            bookings: self.bookings(&person.person_id)?,
            missing_forms: missing(&person.person_id, self.repos, self.ask)?,
            to_scan: unscanned(&person.person_id, self.ask.now, self.repos)?,
            person,
        })
    }
}

impl Query for FindAtDesk {
    type Answer = AtDesk;
    const FACTS: Facts = Facts {
        name: "find_at_desk",
        path: "/api/v1/desk/find",
        title: "Find a person at the desk",
        description: "Those a search finds, or one person, each with the passes they can use, what they have booked in this studio for the next week, and the forms they still have to sign.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadPeople),
    };

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            search: Some("ma".to_owned()),
            person_id: None,
        }
    }

    fn needs(&self) -> Need {
        let studio = Scope::Studio(self.studio_id.clone());
        Need::Can(Permission::PeopleView, studio)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<AtDesk, Stop> {
        let here = setting(&self.studio_id, repos, ask)?;
        let since = here.studio.time_zone.start_of(here.today);
        let people = people(self, repos)?;
        if people.is_empty() {
            return Ok(AtDesk { items: Vec::new() });
        }
        let desk = Desk {
            studio: &self.studio_id,
            known: known(repos)?,
            since: since.unwrap_or(ask.now),
            repos,
            ask,
        };
        let told = people.into_iter().map(|person| desk.told(person));
        Ok(AtDesk {
            items: told.collect::<Result<_, Stop>>()?,
        })
    }
}
