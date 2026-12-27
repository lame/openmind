//! What a studio decides about substitutes, and who can give what.

use std::collections::BTreeSet;

use openmind_contract::me::Done;
use openmind_contract::problem::{FieldCode, ProblemCode};
use openmind_contract::substitutes::{
    GetSubstituteRules, ServiceTeachers, SetServiceTeachers, SetSubstituteRules, SubstituteRules,
    Teachers,
};
use openmind_core::access::{ApiScope, Need, Permission, Scope};
use openmind_core::id::Id;
use openmind_core::substitute::SubstitutePolicy;
use openmind_ports::repos::{DomainEvent, Repos};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, Stop};
use crate::places::kept;
use crate::plan::setting;
use crate::substitutes::teachers;

impl Query for GetSubstituteRules {
    type Answer = SubstituteRules;
    const FACTS: Facts = Facts {
        name: "get_substitute_rules",
        path: "/api/v1/studios/substitute-rules",
        title: "The rules for substitutes",
        description: "Whether a manager has to agree to a substitute, and when managers hear that nobody was found.",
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

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<SubstituteRules, Stop> {
        setting(&self.studio_id, repos, ask)?;
        let rules = repos.places().rules(&self.studio_id)?;
        let rules = rules.ok_or(ProblemCode::NotFound)?;
        Ok(SubstituteRules {
            rules: rules.substitutes,
            version: rules.version,
        })
    }
}

impl Command for SetSubstituteRules {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "set_substitute_rules",
        path: "/api/v1/studios/substitute-rules/set",
        title: "Change the rules for substitutes",
        description: "Sets whether a manager has to agree to a substitute, and how many hours before a class managers hear that nobody was found. They count for whoever is looked for from now on.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditOffer),
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            rules: SubstitutePolicy::default(),
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        Need::Can(Permission::OfferEdit, Scope::Studio(self.studio_id.clone()))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        setting(&self.studio_id, repos, ask)?;
        if !self.rules.is_sound() {
            return Err(Refusal::fields(&[("rules.warn_hours", FieldCode::WrongForm)]).into());
        }
        let places = repos.places();
        kept(places.set_substitute_policy(&self.studio_id, self.rules, self.version)?)?;
        let studio = self.studio_id.clone();
        let event = DomainEvent::StudioChanged { studio };
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(Done {})
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListTeachers {}

impl Query for ListTeachers {
    type Answer = Teachers;
    const FACTS: Facts = Facts {
        name: "list_teachers",
        path: "/api/v1/services/teachers",
        title: "Who can give what",
        description: "The people who can give each class, where someone wrote it down. A service that is missing can be given by every instructor.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::CanSomewhere(Permission::ScheduleView)
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<Teachers, Stop> {
        let rows = teachers(repos)?.into_iter();
        let items = rows.map(|(service_id, person_ids)| ServiceTeachers {
            service_id,
            person_ids,
        });
        Ok(Teachers {
            items: items.collect(),
        })
    }
}

impl Command for SetServiceTeachers {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "set_service_teachers",
        path: "/api/v1/services/teachers/set",
        title: "Say who can give a class",
        description: "Replaces the list of those who can give a class. Only they are asked when it needs a substitute. An empty list means every instructor.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditOffer),
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            service_id: Id::example(1),
            person_ids: vec![Id::example(1)],
        }
    }

    fn needs(&self) -> Need {
        Need::Can(Permission::OfferEdit, Scope::Company)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let mut services = repos.services().all()?.into_iter();
        let service = services.find(|row| row.id == self.service_id && row.kind.is_planned());
        let service = service.ok_or(ProblemCode::NotFound)?.id;
        let grants = repos.team().grants()?.into_iter();
        let staff: BTreeSet<_> = grants.map(|grant| grant.person).collect();
        if !self.person_ids.iter().all(|one| staff.contains(one)) {
            return Err(Refusal::fields(&[("person_ids", FieldCode::WrongForm)]).into());
        }
        repos
            .substitutes()
            .set_teachers(&service, &self.person_ids)?;
        let event = DomainEvent::ServiceChanged { service };
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(Done {})
    }
}
