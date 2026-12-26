//! Who teaches, as clients see them, and who can be put in front of a class.

use std::collections::{BTreeMap, BTreeSet};

use openmind_contract::instructors::{
    InstructorCopy, InstructorInfo, Instructors, ListStaff, SetInstructor, Staff, StaffLine,
};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need, Permission, Scope};
use openmind_core::id::{Id, Person};
use openmind_core::slug::Slug;
use openmind_ports::database::DbFault;
use openmind_ports::repos::directory::Presence;
use openmind_ports::repos::schedule::{Profile, StaffName};
use openmind_ports::repos::{DomainEvent, Repos};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Risk, Stop};
use crate::form::{Form, LONGEST_DESCRIPTION, LONGEST_NAME, LONGEST_SUMMARY};
use crate::people::known;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInstructors {}

impl Query for ListInstructors {
    type Answer = Instructors;
    const FACTS: Facts = Facts {
        name: "list_instructors",
        path: "/api/v1/instructors",
        title: "Who teaches",
        description: "The instructors that the company shows, in its order.",
        from: CalledFrom::StudioSites,
        scope: Some(ApiScope::ReadPublic),
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<Instructors, Stop> {
        let rows = repos.schedule().profiles()?.into_iter();
        let shown = rows.filter(|row| row.published).map(|row| InstructorInfo {
            person_id: row.person,
            slug: row.slug.as_str().to_owned(),
            copy: row.copy,
        });
        Ok(Instructors {
            items: shown.collect(),
        })
    }
}

/// Those whom clients may know of.
pub fn shown_instructors(repos: &dyn Repos) -> Result<BTreeSet<Id<Person>>, DbFault> {
    let rows = repos.schedule().profiles()?.into_iter();
    Ok(rows
        .filter(|row| row.published)
        .map(|row| row.person)
        .collect())
}

fn line(one: StaffName, profiles: &[Profile]) -> StaffLine {
    let profile = profiles.iter().find(|row| row.person == one.person);
    StaffLine {
        person_id: one.person,
        given_name: one.name.given,
        family_name: one.name.family,
        copy: profile.map(|row| row.copy.clone()),
        position: profile.map_or(0, |row| row.position),
        published: profile.is_some_and(|row| row.published),
    }
}

impl Query for ListStaff {
    type Answer = Staff;
    const FACTS: Facts = Facts {
        name: "list_staff",
        path: "/api/v1/instructors/staff",
        title: "Who can teach here",
        description: "Everyone with a role in a studio, with what clients see about them.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::Can(
            Permission::ScheduleView,
            Scope::Studio(self.studio_id.clone()),
        )
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<Staff, Stop> {
        let profiles = repos.schedule().profiles()?;
        let staff = repos.schedule().staff_of(&self.studio_id)?.into_iter();
        Ok(Staff {
            items: staff.map(|one| line(one, &profiles)).collect(),
        })
    }
}

fn read_copy(form: &mut Form, copy: &InstructorCopy) -> InstructorCopy {
    InstructorCopy {
        name: form.text("copy.name", &copy.name, LONGEST_NAME),
        summary: form.maybe_text("copy.summary", &copy.summary, LONGEST_SUMMARY),
        description: form.lines("copy.description", &copy.description, LONGEST_DESCRIPTION),
    }
}

/// The one they have, or one of the name that was given first.
fn slug(name: &str, own: &SetInstructor, repos: &dyn Repos) -> Result<Slug, Stop> {
    let profiles = repos.schedule().profiles()?;
    if let Some(row) = profiles.iter().find(|row| row.person == own.person_id) {
        return Ok(row.slug.clone());
    }
    let otherwise: Slug = "instructor".parse().map_err(|_| ProblemCode::Unavailable)?;
    let taken: Vec<_> = profiles.into_iter().map(|row| row.slug).collect();
    Ok(Slug::of(name, &otherwise).apart_from(&taken))
}

impl Command for SetInstructor {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "set_instructor",
        path: "/api/v1/instructors/set",
        title: "Describe an instructor",
        description: "Writes what clients see about someone who teaches, and whether they see it at all.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditOffer),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        let copy = InstructorCopy {
            name: "Ana".to_owned(),
            summary: "Teaches slow classes.".to_owned(),
            description: String::new(),
        };
        Self {
            person_id: Id::example(1),
            copy: BTreeMap::from([("en".to_owned(), copy)]),
            position: 1,
            published: true,
        }
    }

    fn needs(&self) -> Need {
        Need::Can(Permission::OfferEdit, Scope::Company)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        if known(&self.person_id, repos)?.presence == Presence::Archived {
            return Err(ProblemCode::NotFound.into());
        }
        let company = repos.company().get()?.ok_or(ProblemCode::NotSetUp)?;
        let own = &company.default_locale;
        let mut form = Form::default();
        form.languages("copy", &self.copy, own);
        let copy = self.copy.iter();
        let copy = copy.map(|(language, copy)| (language.clone(), read_copy(&mut form, copy)));
        let copy: BTreeMap<_, _> = copy.collect();
        form.finish()?;
        let name = copy.get(own.as_str()).map_or("", |copy| &copy.name);
        let profile = Profile {
            person: self.person_id.clone(),
            slug: slug(name, self, repos)?,
            copy,
            position: self.position,
            published: self.published,
        };
        repos.schedule().set_profile(&profile)?;
        let person = profile.person;
        let event = DomainEvent::InstructorChanged { person };
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(Done {})
    }
}
