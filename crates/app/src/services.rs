//! What the company offers. A service belongs to no studio, so only who runs the offer of the whole
//! company changes it.

use std::collections::BTreeMap;

use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_contract::services::{
    ArchiveService, ChangeService, CreateService, ServiceCopy, ServiceCreated, ServiceInfo,
    Services,
};
use openmind_core::access::{ApiScope, Need, Permission, Scope};
use openmind_core::id::{Id, Service};
use openmind_core::locale::Locale;
use openmind_core::service::{Delivery, ServiceKind};
use openmind_core::slug::Slug;
use openmind_ports::repos::services::ServiceRow;
use openmind_ports::repos::{DomainEvent, Repos, Saved};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Risk, Stop};
use crate::form::{Form, LONGEST_NAME};
use crate::places::MOST_PLACES;

const LONGEST_SUMMARY: usize = 300;
const LONGEST_DESCRIPTION: usize = 5000;
const SHORTEST_MINUTES: u32 = 5;
/// A whole day.
const LONGEST_MINUTES: u32 = 1440;

fn runs_offer() -> Need {
    Need::Can(Permission::OfferEdit, Scope::Company)
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListServices {}

impl Query for ListServices {
    type Answer = Services;
    const FACTS: Facts = Facts {
        name: "list_services",
        path: "/api/v1/services",
        title: "What the company offers",
        description: "The classes, courses and private sessions there are, in every language they are described in.",
        from: CalledFrom::StudioSites,
        scope: Some(ApiScope::ReadPublic),
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<Services, Stop> {
        let rows = repos.services().all()?.into_iter();
        let items = rows.map(|row| ServiceInfo {
            service_id: row.id,
            kind: row.kind,
            slug: row.slug.as_str().to_owned(),
            copy: row.copy,
            minutes: row.minutes,
            default_capacity: row.default_capacity,
            delivery: row.delivery,
            version: row.version,
        });
        Ok(Services {
            items: items.collect(),
        })
    }
}

/// What is said in one language.
fn read_copy(form: &mut Form, copy: &ServiceCopy) -> ServiceCopy {
    // Lines are part of a description, and nowhere else.
    let lines: Vec<_> = copy.description.lines().map(str::trim_end).collect();
    let lines = lines.iter();
    let fits = lines.clone().all(|line| !line.contains(char::is_control));
    form.check("copy.description", fits);
    let words = lines.copied().collect::<Vec<_>>().join("\n");
    let words = words.trim().to_owned();
    form.check(
        "copy.description",
        words.chars().count() <= LONGEST_DESCRIPTION,
    );
    ServiceCopy {
        name: form.text("copy.name", &copy.name, LONGEST_NAME),
        summary: form.maybe_text("copy.summary", &copy.summary, LONGEST_SUMMARY),
        description: words,
    }
}

/// The service `row` as it was described. It must have the company's own language, because that is
/// shown to whoever reads none of the others.
fn described(
    copy: &BTreeMap<String, ServiceCopy>,
    row: ServiceRow,
    repos: &dyn Repos,
) -> Result<ServiceRow, Stop> {
    let company = repos.company().get()?.ok_or(ProblemCode::NotSetUp)?;
    let mut form = Form::default();
    form.check("copy", copy.contains_key(company.default_locale.as_str()));
    form.check(
        "copy",
        copy.keys().all(|name| name.parse::<Locale>().is_ok()),
    );
    form.check(
        "minutes",
        (SHORTEST_MINUTES..=LONGEST_MINUTES).contains(&row.minutes),
    );
    let fits = (1..=MOST_PLACES).contains(&row.default_capacity);
    form.check("default_capacity", fits);
    let copy = copy.iter();
    let copy = copy.map(|(language, copy)| (language.clone(), read_copy(&mut form, copy)));
    let copy = copy.collect();
    form.finish()?;
    Ok(ServiceRow { copy, ..row })
}

fn service(id: &Id<Service>, repos: &dyn Repos) -> Result<ServiceRow, Stop> {
    let mut rows = repos.services().all()?.into_iter();
    Ok(rows
        .find(|row| row.id == *id)
        .ok_or(ProblemCode::NotFound)?)
}

fn note(service: Id<Service>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
    let event = DomainEvent::ServiceChanged { service };
    repos.events().add(&event, ask.actor, ask.now)?;
    Ok(Done {})
}

fn example_copy() -> BTreeMap<String, ServiceCopy> {
    let copy = ServiceCopy {
        name: "Morning flow".to_owned(),
        summary: "A slow start to the day.".to_owned(),
        description: String::new(),
    };
    BTreeMap::from([("en".to_owned(), copy)])
}

/// The slug comes from the name in the company's own language, and never changes.
fn new_slug(copy: &BTreeMap<String, ServiceCopy>, repos: &dyn Repos) -> Result<Slug, Stop> {
    let company = repos.company().get()?.ok_or(ProblemCode::NotSetUp)?;
    let otherwise: Slug = "service".parse().map_err(|_| ProblemCode::Unavailable)?;
    let own = copy.get(company.default_locale.as_str());
    let name = own.map_or("", |copy| copy.name.as_str());
    Ok(Slug::of(name, &otherwise).apart_from(&repos.services().slugs()?))
}

impl Command for CreateService {
    type Done = ServiceCreated;
    const FACTS: Facts = Facts {
        name: "create_service",
        path: "/api/v1/services/create",
        title: "Add to the offer",
        description: "Adds a kind of class, course or private session.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditOffer),
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            kind: ServiceKind::Class,
            copy: example_copy(),
            minutes: 60,
            default_capacity: 12,
            delivery: Delivery::InPerson,
        }
    }

    fn needs(&self) -> Need {
        runs_offer()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<ServiceCreated, Stop> {
        let new = ServiceRow {
            id: ask.new_id()?,
            kind: self.kind,
            slug: new_slug(&self.copy, repos)?,
            copy: BTreeMap::new(),
            minutes: self.minutes,
            default_capacity: self.default_capacity,
            delivery: self.delivery,
            version: 1,
        };
        let row = described(&self.copy, new, repos)?;
        repos.services().add(&row)?;
        note(row.id.clone(), repos, ask)?;
        Ok(ServiceCreated { service_id: row.id })
    }
}

impl Command for ChangeService {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "change_service",
        path: "/api/v1/services/change",
        title: "Change what is offered",
        description: "Replaces what is said about a service, its length and its places. Times that are planned already stay as they are.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditOffer),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            service_id: Id::example(1),
            copy: example_copy(),
            minutes: 60,
            default_capacity: 12,
            delivery: Delivery::InPerson,
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        runs_offer()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let row = ServiceRow {
            minutes: self.minutes,
            default_capacity: self.default_capacity,
            delivery: self.delivery,
            version: self.version,
            ..service(&self.service_id, repos)?
        };
        let row = described(&self.copy, row, repos)?;
        if repos.services().change(&row)? == Saved::SomeoneElseChangedIt {
            return Err(ProblemCode::ChangedMeanwhile.into());
        }
        note(row.id, repos, ask)
    }
}

impl Command for ArchiveService {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "archive_service",
        path: "/api/v1/services/archive",
        title: "Remove from the offer",
        description: "Removes a service, so it can no longer be planned or found.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditOffer),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            service_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        runs_offer()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let id = service(&self.service_id, repos)?.id;
        repos.services().archive(&id, ask.now)?;
        note(id, repos, ask)
    }
}
